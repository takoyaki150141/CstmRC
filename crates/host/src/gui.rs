use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use extension_change_core::config::Config;
use extension_change_core::paths;
use extension_change_core::plugin::{self, ActionEntry, OptionSpec};
use serde_json::{Map, Value};
use slint::{Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::clipboard;
use crate::engine::{self, Emit, JobEvent};
use crate::updates;

const UPDATE_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

slint::include_modules!();

enum Msg {
    Event(JobEvent),
    Done(Result<(), String>),
}

struct AppState {
    files_model: Rc<VecModel<FileRow>>,
    actions: RefCell<Vec<ActionEntry>>,
    action_labels: Rc<VecModel<SharedString>>,
    options_model: Rc<VecModel<OptionRow>>,
    option_specs: RefCell<Vec<OptionSpec>>,
    option_values: RefCell<Vec<Value>>,
    options_dirty: Cell<bool>,
    current_action_key: RefCell<Option<String>>,
    formats: Rc<VecModel<SharedString>>,
    format_actions: RefCell<Vec<Option<ActionEntry>>>,
    logs: Rc<VecModel<SharedString>>,
    plugins_model: Rc<VecModel<PluginRow>>,
    plugin_keys: RefCell<Vec<String>>,
    files: RefCell<Vec<PathBuf>>,
    plugin_dirs: Vec<PathBuf>,
    config_path: PathBuf,
    config: RefCell<Config>,
    job_rx: RefCell<Option<Receiver<Msg>>>,
    job_active: RefCell<bool>,
    pulse: Cell<f32>,
    urls: RefCell<Vec<String>>,
    initial_action: RefCell<Option<String>>,
    updating: Arc<AtomicBool>,
    last_update_check: Rc<Cell<Option<Instant>>>,
}

struct App {
    main: MainWindow,
    #[allow(dead_code)]
    settings: SettingsWindow,
    state: Rc<AppState>,
    _timer: Timer,
}

pub fn run(
    files: Vec<PathBuf>,
    initial_action: Option<String>,
    output: Option<PathBuf>,
    plugin_dirs: Vec<PathBuf>,
    config_path: PathBuf,
    config: Config,
) -> Result<(), String> {
    let app = App::new(
        files,
        initial_action,
        output,
        plugin_dirs,
        config_path,
        config,
    )?;
    app.main.show().map_err(|e| e.to_string())?;
    slint::run_event_loop().map_err(|e| e.to_string())
}

pub fn run_progress(
    action: ActionEntry,
    files: Vec<PathBuf>,
    output: Option<PathBuf>,
) -> Result<(), String> {
    let window = ProgressWindow::new().map_err(|e| e.to_string())?;
    window.set_heading(format!("{} / {}", action.plugin.manifest.name, action.action.name).into());
    let first_name = files
        .first()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("ファイル");
    window.set_status(format!("処理中: {first_name}").into());
    window.set_progress(0.0);
    window.set_finished(false);

    window.on_dismiss(|| {
        let _ = slint::quit_event_loop();
    });

    let options = Config::load(&paths::config_path())
        .options
        .get(&action.key())
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    let rx = spawn_job(&action, files, output, None, options);
    let rx = Rc::new(RefCell::new(Some(rx)));
    let urls: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let timer = Timer::default();
    {
        let weak = window.as_weak();
        let mut pulse = 0.0f32;
        timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            if !ui.get_finished() {
                pulse = (pulse + 0.02) % 1.0;
                ui.set_pulse(pulse);
            }
            let mut events = Vec::new();
            let mut done = None;
            {
                if let Some(receiver) = rx.borrow().as_ref() {
                    for msg in receiver.try_iter() {
                        match msg {
                            Msg::Event(event) => events.push(event),
                            Msg::Done(result) => done = Some(result),
                        }
                    }
                }
            }

            for event in events {
                match event {
                    JobEvent::Log(message) => {
                        ui.set_status(short(&message, 52).into());
                    }
                    JobEvent::Progress(value) => ui.set_progress(value),
                    JobEvent::FileDone { output, .. } => {
                        let name = output
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("出力");
                        ui.set_status(format!("保存: {name}").into());
                    }
                    JobEvent::Url(url) => {
                        urls.borrow_mut().push(url.clone());
                        let all = urls.borrow().join("\n");
                        match clipboard::set_text(&all) {
                            Ok(()) => {
                                ui.set_status(short(&format!("URLをコピー: {url}"), 52).into())
                            }
                            Err(error) => ui.set_status(
                                short(&format!("URL: {url} (コピー失敗: {error})"), 60).into(),
                            ),
                        }
                    }
                }
            }

            if let Some(result) = done {
                rx.borrow_mut().take();
                match result {
                    Ok(()) => {
                        ui.set_progress(1.0);
                        ui.set_status("完了".into());
                        ui.set_finished(true);
                        std::thread::spawn(|| {
                            std::thread::sleep(Duration::from_millis(1800));
                            let _ = slint::invoke_from_event_loop(|| {
                                let _ = slint::quit_event_loop();
                            });
                        });
                    }
                    Err(message) => {
                        ui.set_status(short(&format!("エラー: {message}"), 60).into());
                        ui.set_finished(true);
                    }
                }
            }
        });
    }

    window.show().map_err(|e| e.to_string())?;
    slint::run_event_loop().map_err(|e| e.to_string())
}

impl App {
    fn new(
        files: Vec<PathBuf>,
        initial_action: Option<String>,
        output: Option<PathBuf>,
        plugin_dirs: Vec<PathBuf>,
        config_path: PathBuf,
        config: Config,
    ) -> Result<App, String> {
        let main = MainWindow::new().map_err(|e| e.to_string())?;
        let settings = SettingsWindow::new().map_err(|e| e.to_string())?;

        main.set_version(env!("CARGO_PKG_VERSION").into());
        main.set_progress(0.0);
        main.set_status("待機中".into());
        main.set_update_available(false);
        main.set_update_version("".into());
        settings.set_update_check(config.update_check);
        main.set_output_dir(
            output
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
        );

        let files_model = Rc::new(VecModel::from(Vec::<FileRow>::new()));
        let action_labels = Rc::new(VecModel::from(Vec::<SharedString>::new()));
        let options_model = Rc::new(VecModel::from(Vec::<OptionRow>::new()));
        let formats = Rc::new(VecModel::from(Vec::<SharedString>::new()));
        let logs = Rc::new(VecModel::from(Vec::<SharedString>::new()));
        let plugins_model = Rc::new(VecModel::from(Vec::<PluginRow>::new()));

        main.set_files(ModelRc::from(files_model.clone()));
        main.set_actions(ModelRc::from(action_labels.clone()));
        main.set_options(ModelRc::from(options_model.clone()));
        main.set_formats(ModelRc::from(formats.clone()));
        main.set_logs(ModelRc::from(logs.clone()));
        settings.set_plugins(ModelRc::from(plugins_model.clone()));

        let (plugin_rows, plugin_keys) = build_plugin_rows(&plugin_dirs, &config);
        plugins_model.set_vec(plugin_rows);

        let state = Rc::new(AppState {
            files_model,
            actions: RefCell::new(Vec::new()),
            action_labels,
            options_model,
            option_specs: RefCell::new(Vec::new()),
            option_values: RefCell::new(Vec::new()),
            options_dirty: Cell::new(false),
            current_action_key: RefCell::new(None),
            formats,
            format_actions: RefCell::new(Vec::new()),
            logs,
            plugins_model,
            plugin_keys: RefCell::new(plugin_keys),
            files: RefCell::new(Vec::new()),
            plugin_dirs,
            config_path,
            config: RefCell::new(config),
            job_rx: RefCell::new(None),
            job_active: RefCell::new(false),
            pulse: Cell::new(0.0),
            urls: RefCell::new(Vec::new()),
            initial_action: RefCell::new(initial_action),
            updating: Arc::new(AtomicBool::new(false)),
            last_update_check: Rc::new(Cell::new(None)),
        });

        {
            let state = state.clone();
            let weak = main.as_weak();
            main.on_run(move || {
                if let Some(ui) = weak.upgrade() {
                    start_job(&state, &ui);
                }
            });
        }
        {
            let weak = main.as_weak();
            main.on_browse(move || {
                if let Some(ui) = weak.upgrade() {
                    pick_output(&ui);
                }
            });
        }
        {
            let settings_weak = settings.as_weak();
            main.on_open_settings(move || {
                if let Some(window) = settings_weak.upgrade() {
                    let _ = window.show();
                }
            });
        }
        {
            let state = state.clone();
            let weak = main.as_weak();
            main.on_install_update(move || {
                let source = state.config.borrow().update_source();
                if let Some(ui) = weak.upgrade() {
                    match updates::install(&source) {
                        Ok(()) => {
                            ui.set_status("更新を開始しました".into());
                            log_line(&state, "App Installer で更新を開始しました");
                        }
                        Err(error) => {
                            let _ = updates::open_release_page();
                            log_line(&state, &format!("更新を開始できません: {error}"));
                            ui.set_status("更新ページを開きました".into());
                        }
                    }
                }
            });
        }
        {
            let weak = main.as_weak();
            main.on_dismiss_update(move || {
                if let Some(ui) = weak.upgrade() {
                    ui.set_update_available(false);
                }
            });
        }
        {
            let state = state.clone();
            let weak = main.as_weak();
            main.on_action_changed(move |index| {
                if let Some(ui) = weak.upgrade() {
                    flush_options(&state);
                    rebuild_options(&state, &ui, index.max(0) as usize);
                }
            });
        }
        {
            let state = state.clone();
            main.on_option_text(move |index, text| {
                let index = index.max(0) as usize;
                if let Some(value) = state.option_values.borrow_mut().get_mut(index) {
                    *value = Value::String(text.to_string());
                }
                state.options_dirty.set(true);
            });
        }
        {
            let state = state.clone();
            main.on_option_bool(move |index, checked| {
                let index = index.max(0) as usize;
                if let Some(value) = state.option_values.borrow_mut().get_mut(index) {
                    *value = Value::Bool(checked);
                }
                if let Some(mut row) = state.options_model.row_data(index) {
                    row.checked = checked;
                    state.options_model.set_row_data(index, row);
                }
                state.options_dirty.set(true);
            });
        }
        {
            let state = state.clone();
            main.on_option_select(move |index, choice| {
                let index = index.max(0) as usize;
                let specs = state.option_specs.borrow();
                let selected = specs
                    .get(index)
                    .and_then(|spec| spec.choices.get(choice.max(0) as usize))
                    .cloned();
                drop(specs);
                if let Some(selected) = selected {
                    if let Some(value) = state.option_values.borrow_mut().get_mut(index) {
                        *value = Value::String(selected.clone());
                    }
                    if let Some(mut row) = state.options_model.row_data(index) {
                        row.choice = choice.max(0);
                        row.text = selected.into();
                        state.options_model.set_row_data(index, row);
                    }
                    state.options_dirty.set(true);
                }
            });
        }
        {
            let state = state.clone();
            main.on_option_browse(move |index| {
                let index = index.max(0) as usize;
                let kind = state
                    .option_specs
                    .borrow()
                    .get(index)
                    .map(|spec| spec.kind().to_string());
                let picked = match kind.as_deref() {
                    Some("folder") => rfd::FileDialog::new()
                        .set_title("フォルダを選択")
                        .pick_folder()
                        .map(|path| path.to_string_lossy().into_owned()),
                    Some("file") => rfd::FileDialog::new()
                        .set_title("ファイルを選択")
                        .pick_file()
                        .map(|path| path.to_string_lossy().into_owned()),
                    _ => None,
                };
                if let Some(picked) = picked {
                    if let Some(value) = state.option_values.borrow_mut().get_mut(index) {
                        *value = Value::String(picked.clone());
                    }
                    if let Some(mut row) = state.options_model.row_data(index) {
                        row.text = picked.into();
                        state.options_model.set_row_data(index, row);
                    }
                    state.options_dirty.set(true);
                }
            });
        }
        {
            let state = state.clone();
            let main_weak = main.as_weak();
            let settings_weak = settings.as_weak();
            settings.on_save(move || {
                if let (Some(ui), Some(window)) = (main_weak.upgrade(), settings_weak.upgrade()) {
                    save_settings(&state, &window, &ui);
                }
            });
        }
        {
            let state = state.clone();
            let main_weak = main.as_weak();
            settings.on_reload(move || {
                if let Some(ui) = main_weak.upgrade() {
                    reload_plugins(&state, &ui);
                }
            });
        }
        settings.on_open_folder(open_plugin_folder);
        {
            let state = state.clone();
            settings.on_toggle(move |index, enabled| {
                let index = index.max(0) as usize;
                if let Some(mut row) = state.plugins_model.row_data(index) {
                    row.enabled = enabled;
                    state.plugins_model.set_row_data(index, row);
                }
            });
        }

        let timer = Timer::default();
        {
            let state = state.clone();
            let weak = main.as_weak();
            timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
                if let Some(ui) = weak.upgrade() {
                    if *state.job_active.borrow() {
                        let next = (state.pulse.get() + 0.02) % 1.0;
                        state.pulse.set(next);
                        ui.set_pulse(next);
                    }
                    drain_job(&state, &ui);
                    if state.options_dirty.get() {
                        state.options_dirty.set(false);
                        flush_options(&state);
                    }
                    if update_due(&state) {
                        check_updates(&state, &ui);
                    }
                }
            });
        }

        let app = App {
            main,
            settings,
            state,
            _timer: timer,
        };
        set_files(&app.state, &app.main, files);
        refresh_actions(&app.state, &app.main);
        update_run_button(&app.state, &app.main);
        Ok(app)
    }
}

fn update_due(state: &AppState) -> bool {
    if state.updating.load(Ordering::Relaxed) || !state.config.borrow().update_check {
        return false;
    }
    match state.last_update_check.get() {
        Some(at) => at.elapsed() >= UPDATE_INTERVAL,
        None => true,
    }
}

fn check_updates(state: &AppState, ui: &MainWindow) {
    if state.updating.swap(true, Ordering::Relaxed) {
        return;
    }
    let source = state.config.borrow().update_source();
    state.last_update_check.set(Some(Instant::now()));

    let updating = state.updating.clone();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = updates::check(&source);
        if std::env::var_os("EXTENSION_CHANGE_DEBUG_UPDATE").is_some() {
            eprintln!("update check {source}: {result:?}");
        }
        let _ = slint::invoke_from_event_loop(move || {
            updating.store(false, Ordering::Relaxed);
            if let (Some(ui), Ok(Some(version))) = (weak.upgrade(), result) {
                ui.set_update_version(version.into());
                ui.set_update_available(true);
            }
        });
    });
}

fn build_plugin_rows(plugin_dirs: &[PathBuf], config: &Config) -> (Vec<PluginRow>, Vec<String>) {
    let all = plugin::actions_many(plugin_dirs);
    let mut rows = Vec::new();
    let mut keys = Vec::new();
    for action in all {
        let key = action.key();
        keys.push(key.clone());
        rows.push(PluginRow {
            label: format!("{} / {}", action.plugin.manifest.name, action.action.name).into(),
            enabled: config.is_enabled(&key),
        });
    }
    (rows, keys)
}

fn set_files(state: &AppState, ui: &MainWindow, files: Vec<PathBuf>) {
    let rows: Vec<FileRow> = files
        .iter()
        .map(|file| FileRow {
            name: file
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("")
                .into(),
            kind: file_kind(file).into(),
            size: std::fs::metadata(file)
                .map(|meta| format_size(meta.len()))
                .unwrap_or_default()
                .into(),
        })
        .collect();
    state.files_model.set_vec(rows);
    ui.set_file_count(files.len() as i32);
    *state.files.borrow_mut() = files;
    refresh_actions(state, ui);
}

fn refresh_actions(state: &AppState, ui: &MainWindow) {
    let files = state.files.borrow().clone();
    let all = plugin::actions_many(&state.plugin_dirs);
    let config = state.config.borrow();

    let filtered: Vec<ActionEntry> = all
        .into_iter()
        .filter(|action| config.is_enabled(&action.key()))
        .filter(|action| {
            files.is_empty() || files.iter().any(|file| extension_matches(action, file))
        })
        .collect();
    drop(config);

    let labels: Vec<SharedString> = filtered
        .iter()
        .map(|action| format!("{} / {}", action.plugin.manifest.name, action.action.name).into())
        .collect();
    state.action_labels.set_vec(labels);

    let wanted = state.initial_action.borrow().clone();
    let selected = wanted
        .as_ref()
        .and_then(|key| filtered.iter().position(|action| &action.key() == key))
        .unwrap_or(0);
    ui.set_current_action(if filtered.is_empty() {
        0
    } else {
        selected as i32
    });
    let ffmpeg_index = filtered
        .iter()
        .position(|action| action.key() == "ffmpeg-other/convert")
        .map(|index| index as i32)
        .unwrap_or(-1);
    ui.set_ffmpeg_index(ffmpeg_index);

    let mut choices = Vec::new();
    let mut format_actions = Vec::new();
    for action in &filtered {
        if action.key() == "ffmpeg-other/convert" {
            continue;
        }
        choices.push(
            format!(
                "操作: {} / {}",
                action.plugin.manifest.name, action.action.name
            )
            .into(),
        );
        format_actions.push(Some(action.clone()));
    }
    let mut mp4_index = 0;
    for extension in ffmpeg_formats() {
        if extension == "mp4" {
            mp4_index = choices.len();
        }
        choices.push(extension.into());
        format_actions.push(None);
    }
    state.formats.set_vec(choices);
    ui.set_current_format(mp4_index as i32);
    *state.format_actions.borrow_mut() = format_actions;

    *state.actions.borrow_mut() = filtered;
    let index = ui.get_current_action().max(0) as usize;
    rebuild_options(state, ui, index);
    update_run_button(state, ui);
}

fn value_to_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn option_row(spec: &OptionSpec, value: &Value) -> OptionRow {
    let kind = spec.kind();
    let choices: Vec<SharedString> = spec
        .choices
        .iter()
        .map(|choice| SharedString::from(choice.clone()))
        .collect();
    let choice = if kind == "select" {
        let current = value_to_text(value);
        spec.choices
            .iter()
            .position(|candidate| candidate == &current)
            .unwrap_or(0) as i32
    } else {
        0
    };
    OptionRow {
        label: spec.title().into(),
        kind: kind.into(),
        text: value_to_text(value).into(),
        checked: value.as_bool().unwrap_or(false),
        choices: ModelRc::new(VecModel::from(choices)),
        choice,
        placeholder: spec.placeholder.clone().unwrap_or_default().into(),
    }
}

fn rebuild_options(state: &AppState, ui: &MainWindow, action_index: usize) {
    let (key, specs) = {
        let actions = state.actions.borrow();
        match actions.get(action_index) {
            Some(action) => (Some(action.key()), action.options().to_vec()),
            None => (None, Vec::new()),
        }
    };
    let stored = key
        .as_ref()
        .and_then(|key| state.config.borrow().options.get(key).cloned());
    let stored = stored.as_ref().and_then(Value::as_object);
    let mut values = Vec::with_capacity(specs.len());
    let mut rows = Vec::with_capacity(specs.len());
    for spec in &specs {
        let value = stored
            .and_then(|map| map.get(&spec.id).cloned())
            .unwrap_or_else(|| spec.default_value());
        rows.push(option_row(spec, &value));
        values.push(value);
    }
    *state.option_specs.borrow_mut() = specs;
    *state.option_values.borrow_mut() = values;
    *state.current_action_key.borrow_mut() = key;
    state.options_model.set_vec(rows);
    ui.set_options(ModelRc::from(state.options_model.clone()));
}

fn collect_options(state: &AppState) -> Value {
    let specs = state.option_specs.borrow();
    let values = state.option_values.borrow();
    let mut map = Map::new();
    for (spec, value) in specs.iter().zip(values.iter()) {
        let converted = match spec.kind() {
            "bool" => Value::Bool(value.as_bool().unwrap_or(false)),
            "number" => match value {
                Value::Number(number) => Value::from(number.as_f64().unwrap_or(0.0)),
                Value::String(text) => {
                    let text = text.trim();
                    if let Ok(integer) = text.parse::<i64>() {
                        Value::from(integer)
                    } else if let Ok(float) = text.parse::<f64>() {
                        Value::from(float)
                    } else {
                        Value::from(0)
                    }
                }
                _ => Value::from(0),
            },
            "select" => value.clone(),
            _ => Value::String(value_to_text(value)),
        };
        map.insert(spec.id.clone(), converted);
    }
    Value::Object(map)
}

fn flush_options(state: &AppState) {
    state.options_dirty.set(false);
    let Some(key) = state.current_action_key.borrow().clone() else {
        return;
    };
    let value = collect_options(state);
    let mut config = state.config.borrow_mut();
    if config.options.get(&key) == Some(&value) {
        return;
    }
    config.options.insert(key, value);
    let _ = config.save(&state.config_path);
}

fn update_run_button(state: &AppState, ui: &MainWindow) {
    let busy = *state.job_active.borrow();
    let ready = !busy && !state.files.borrow().is_empty() && !state.actions.borrow().is_empty();
    ui.set_busy(busy);
    ui.set_can_run(ready);
}

fn start_job(state: &AppState, ui: &MainWindow) {
    if *state.job_active.borrow() {
        return;
    }
    let index = ui.get_current_action().max(0) as usize;
    let Some(action) = state.actions.borrow().get(index).cloned() else {
        log_line(state, "操作が選ばれていません。");
        return;
    };
    let files = state.files.borrow().clone();
    if files.is_empty() {
        log_line(state, "ファイルが選ばれていません。");
        return;
    }

    let (action, target_format) = if action.key() == "ffmpeg-other/convert" {
        let format_index = ui.get_current_format().max(0) as usize;
        let selected_action = state
            .format_actions
            .borrow()
            .get(format_index)
            .cloned()
            .flatten();
        if let Some(selected) = selected_action {
            (selected, None)
        } else {
            let format = state
                .formats
                .row_data(format_index)
                .map(|value| value.to_string())
                .unwrap_or_default();
            if format.trim().is_empty() {
                log_line(state, "出力形式が選ばれていません。");
                return;
            }
            (action, Some(format))
        }
    } else {
        (action, None)
    };

    let out_text = ui.get_output_dir().to_string();
    let out_text = out_text.trim().to_string();
    let output = if out_text.is_empty() {
        None
    } else {
        Some(PathBuf::from(out_text.clone()))
    };
    flush_options(state);
    {
        let mut config = state.config.borrow_mut();
        config.output_dir = if out_text.is_empty() {
            None
        } else {
            Some(out_text)
        };
        let _ = config.save(&state.config_path);
    }
    let options = collect_options(state);

    *state.job_active.borrow_mut() = true;
    state.logs.clear();
    state.urls.borrow_mut().clear();
    ui.set_progress(0.0);
    ui.set_status("実行中...".into());
    update_run_button(state, ui);
    log_line(state, &format!("開始: {}", action.action.name));

    let rx = spawn_job(&action, files, output, target_format, options);
    *state.job_rx.borrow_mut() = Some(rx);
}

fn drain_job(state: &AppState, ui: &MainWindow) {
    let mut events = Vec::new();
    let mut done = None;
    {
        let rx = state.job_rx.borrow();
        if let Some(rx) = rx.as_ref() {
            for msg in rx.try_iter() {
                match msg {
                    Msg::Event(event) => events.push(event),
                    Msg::Done(result) => done = Some(result),
                }
            }
        }
    }

    for event in events {
        match event {
            JobEvent::Log(message) => {
                log_line(state, &message);
                ui.set_status(short(&message, 44).into());
            }
            JobEvent::Progress(value) => ui.set_progress(value),
            JobEvent::FileDone { input, output } => {
                log_line(
                    state,
                    &format!("{} -> {}", clean_path(&input), clean_path(&output)),
                );
                ui.set_status(
                    format!(
                        "保存: {}",
                        output
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("出力")
                    )
                    .into(),
                );
            }
            JobEvent::Url(url) => {
                state.urls.borrow_mut().push(url.clone());
                let all = state.urls.borrow().join("\n");
                match clipboard::set_text(&all) {
                    Ok(()) => {
                        log_line(state, &format!("URLをコピー: {url}"));
                        ui.set_status(short(&format!("コピー: {url}"), 44).into());
                    }
                    Err(error) => {
                        log_line(state, &format!("URL: {url}"));
                        log_line(state, &format!("クリップボードにコピーできません: {error}"));
                        ui.set_status("URLのコピーに失敗".into());
                    }
                }
            }
        }
    }

    if let Some(result) = done {
        state.job_rx.borrow_mut().take();
        *state.job_active.borrow_mut() = false;
        match result {
            Ok(()) => {
                ui.set_progress(1.0);
                ui.set_status("完了".into());
                log_line(state, "完了");
            }
            Err(message) => {
                ui.set_status(short(&format!("エラー: {message}"), 44).into());
                log_line(state, &format!("エラー: {message}"));
            }
        }
        update_run_button(state, ui);
    }
}

fn log_line(state: &AppState, message: &str) {
    state.logs.push(message.into());
    while state.logs.row_count() > 500 {
        state.logs.remove(0);
    }
}

fn pick_output(ui: &MainWindow) {
    if let Some(dir) = rfd::FileDialog::new()
        .set_title("出力先フォルダ")
        .pick_folder()
    {
        ui.set_output_dir(dir.to_string_lossy().into_owned().into());
    }
}

fn open_plugin_folder() {
    let dir = paths::user_plugin_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
}

fn save_settings(state: &AppState, settings: &SettingsWindow, ui: &MainWindow) {
    {
        let keys = state.plugin_keys.borrow();
        let mut config = state.config.borrow_mut();
        for index in 0..state.plugins_model.row_count() {
            if let (Some(key), Some(row)) = (keys.get(index), state.plugins_model.row_data(index)) {
                config.set_enabled(key, row.enabled);
            }
        }
        let enabled = settings.get_update_check();
        if enabled && !config.update_check {
            state.last_update_check.set(None);
        }
        config.update_check = enabled;
        let _ = config.save(&state.config_path);
    }
    refresh_actions(state, ui);
    let _ = settings.hide();
}

fn reload_plugins(state: &AppState, ui: &MainWindow) {
    let (rows, keys) = build_plugin_rows(&state.plugin_dirs, &state.config.borrow());
    state.plugins_model.set_vec(rows);
    *state.plugin_keys.borrow_mut() = keys;
    refresh_actions(state, ui);
    log_line(state, "プラグインを再読み込みしました。");
}

fn spawn_job(
    action: &ActionEntry,
    files: Vec<PathBuf>,
    output: Option<PathBuf>,
    target_format: Option<String>,
    options: Value,
) -> Receiver<Msg> {
    let (tx, rx) = mpsc::channel();
    let emit_tx = tx.clone();
    let emit: Emit = Arc::new(move |event| {
        let _ = emit_tx.send(Msg::Event(event));
    });

    let action = action.clone();
    std::thread::spawn(move || {
        let result = if action.key() == "ffmpeg-other/convert" {
            engine::run_ffmpeg_other(
                &action,
                &files,
                output,
                target_format.as_deref().unwrap_or("mp4"),
                emit,
            )
        } else {
            engine::run_job(&action, &files, output, options, emit)
        };
        let _ = tx.send(Msg::Done(result.map_err(|error| format!("{error:#}"))));
    });

    rx
}

fn extension_matches(action: &ActionEntry, file: &Path) -> bool {
    let ext = file
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    action.matches_extension(ext)
}

fn ffmpeg_formats() -> Vec<String> {
    include_str!("ffmpeg_formats.txt")
        .lines()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .collect()
}

fn file_kind(path: &Path) -> String {
    match path.extension().and_then(|value| value.to_str()) {
        Some(ext) if !ext.is_empty() => format!("{} ファイル", ext.to_ascii_uppercase()),
        _ => "ファイル".to_string(),
    }
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.1} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

fn short(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

fn clean_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}
