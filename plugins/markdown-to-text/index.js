module.exports = function (ctx) {
  if (ctx.files.length === 0) {
    ctx.log("変換するファイルがありません。");
    return;
  }

  for (let i = 0; i < ctx.files.length; i++) {
    const file = ctx.files[i];
    const out = ctx.markdownToText(file);
    ctx.log(file.name + " -> " + out);
    ctx.progress((i + 1) / ctx.files.length);
  }
};
