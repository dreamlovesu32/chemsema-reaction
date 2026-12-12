# ChemSema Reaction

**中文** · [English](README.md) · [ChemSema](https://github.com/dreamlovesu32/chemsema) · [MIT](LICENSE)

**实验性反应导入工具。** 将可编辑的反应式整理为可复核的 JSON 草稿。Rust 解析器读取分子结构、箭头、文字和表格，再根据页面布局推断反应角色，以及反应条件和产物的对应关系。

| 输入 | 解析对象 |
| --- | --- |
| CDX、CDXML、CCJS | 文档对象与页面布局 |
| PPTX | OLE 容器内嵌的 ChemDraw 对象 |

只有截图的幻灯片缺少可提取的结构对象。旧版 PPT 需要事先转换，并确认转换后对象仍可编辑。

## 跑通一个实例

安装 Rust 和 Cargo，将两个仓库克隆到同一父目录。[Cargo.toml](Cargo.toml) 通过相对路径引用 ChemSema 引擎。

```sh
git clone https://github.com/dreamlovesu32/chemsema.git
git clone https://github.com/dreamlovesu32/chemsema-reaction.git
cd chemsema-reaction
cargo test
cargo run -- parse ../chemsema/figure1.cdxml --out reaction.json --pretty
```

配合 ChemSema `8e6f995e`，上述示例得到 1 页、14 个分子、5 条记录草稿和 4 条页面警告。这组数字便于核对输出格式，图中实际包含多少个反应仍需人工判断。

## 入库前如何复核

- 确认 `schema` 为 `chemsema.reaction-batch.v1`。保留 `sha256` 以便溯源，对外分享前清理 `sourcePath` 中的敏感路径。
- 逐页将 `molecules`、`texts`、`arrows` 和 `tables` 与原图对照，同时查看批次和页面两级 `warnings`。
- 核对 `records` 中的角色及条件归属。相邻反应共用标注、条件跨页、表格含多个产物时尤其容易误配，即使解析成功也应检查。

[Rust 接口](src/lib.rs)提供 `parse_batch_path`，[数据模型](src/model.rs)定义页面与记录字段。实体匹配和数据库写入由调用方负责。

## 可选的 Linux 插件

单独运行 `cargo run -- parse notebook.pptx --pretty` 可直接在终端查看 JSON。在 Linux 或 WSL 打包前，请先核对 [plugin.json](plugin.json) 中的 CLI 版本要求。

```sh
cargo build --release
scripts/package-linux-plugin.sh --version 0.1.0
```

解压后运行 `install.sh`。若找不到 CLI，可设置 `CHEMSEMA_HOME` 或传入 `--chemsema-prefix`。插件位于该目录下的 `plugins/chemsema-reaction/`。

反馈解析错误时，请附可公开的最小样例、预期角色和相关警告。
