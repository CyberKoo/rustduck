# rustduck

[![许可证](https://img.shields.io/badge/license-BSD--3--Clause-blue)](#许可证)
[![Rust](https://img.shields.io/badge/rust-1.85%2B-blue)](#环境要求)
[![TSDuck](https://img.shields.io/badge/TSDuck-3.44.x-informational)](#环境要求)

在 Rust 中调用 [TSDuck](https://tsduck.io/) 3.44：构建 TSDuck 插件链、通过有界队列
在进程内收发 188 字节 TS 包，以及分析码流。所有可失败操作均返回 `Result`；插件事件码
由绑定层处理，不向调用方暴露任何 TSDuck 原生句柄。

[English](README.md) · [简体中文](README_CN.md)

## 状态与范围

- **1.1.0** —— 在版本匹配的 TSDuck 3.44.x 原生适配器之上的安全 Rust API，发布为
  `rustduck` facade、`rustduck-core`、`rustduck-sys`，以及两个可独立使用的
  `rustduck-ext-*` crate。
- 这是 **binding**，不是纯 Rust 重实现。构建需要安装 TSDuck 3.44.x，运行时需能加载
  其动态库。
- Rust API 与快照模型稳定；其背后的原生依赖不稳定。见
  [稳定性与局限](#稳定性与局限)。

## AI 辅助开发

本项目在开发流程中使用 AI 编程助手。AI 参与的改动遵循 [`AGENTS.md`](AGENTS.md)
与 [`docs/ai/`](docs/ai/) 中的规则，涵盖架构、原生安全边界、测试与发布策略。

## 环境要求

- Rust 1.85 及以上，edition 2024。
- TSDuck 3.44.x，包含开发头文件与运行库。构建会链接本机安装的 TSDuck。

TSDuck 未安装在默认前缀时：

| 变量                 | 用途                  |
| -------------------- | --------------------- |
| `TSDUCK_PREFIX`      | TSDuck 安装前缀       |
| `TSDUCK_INCLUDE_DIR` | TSDuck 头文件所在目录 |
| `TSDUCK_LIBRARY_DIR` | TSDuck 库文件所在目录 |

构建选择路径和 `tsconfig` 值在生成 Cargo 指令前会拒绝控制字符。回调集成测试直接在
已安装的 TSDuck 动态库上运行。

## 安装

```toml
[dependencies]
rustduck = "1"
```

## 快速开始

[`rustduck` API 参考](https://docs.rs/rustduck/latest/rustduck/)包含经过编译验证的
快速开始示例，用于分析 188 字节传输流 packet。

## 能力

| 用途                              | 类型                           |
| --------------------------------- | ------------------------------ |
| 运行 TSDuck 插件链                | `TSProcessor`                  |
| 切换输入                          | `InputSwitcher`                |
| 在进程内收发 188 字节 TS 包       | `MemoryInput` / `MemoryOutput` |
| 统计服务、PID、CA 描述符与码率    | `TSAnalyzer`                   |
| 输出并转发 TSDuck 日志            | `Report` / `ReportForwarder`   |
| 读写 section 与表                 | `SectionFile` + `DuckContext`  |
| 监控主机资源占用                  | `SystemMonitor`                |
| 解析单个 188 字节包               | `ext-transport-stream`         |
| 从 188 / 192 / 204 字节流恢复同步 | `ext-resync`                   |

## Cargo features

| Feature                | 默认 | 启用内容                                                                         |
| ---------------------- | ---- | -------------------------------------------------------------------------------- |
| `ext-transport-stream` | 否   | 借用式 188 字节包解析、包头访问与连续性检查（`rustduck::ext::transport_stream`） |
| `ext-resync`           | 否   | 有界码流重同步；同时启用 `ext-transport-stream`（`rustduck::ext::resync`）       |

## 使用指南

- [处理器与内存端点](https://docs.rs/rustduck/latest/rustduck/struct.TSProcessor.html)
- [传输流分析器](https://docs.rs/rustduck/latest/rustduck/struct.TSAnalyzer.html)
- [日志与诊断转发](https://docs.rs/rustduck/latest/rustduck/struct.Report.html)
- [Section 与表](https://docs.rs/rustduck/latest/rustduck/struct.SectionFile.html)
- [Packet 解析](https://docs.rs/rustduck/latest/rustduck/ext/transport_stream/)
- [码流重同步](https://docs.rs/rustduck/latest/rustduck/ext/resync/)

扩展 crate 是独立的纯 Rust 实现。使用 facade feature 启用扩展命名空间，也可直接依赖
对应的扩展包。

## 线程与生命周期

- `TSProcessor`、`InputSwitcher`、`SystemMonitor`、`TSAnalyzer`、`DuckContext`、
  `Report`、`SectionFile` 均为 `!Send + !Sync`，只能在其创建线程上使用。
- 内存端点是例外：它们是 `Send + Sync`，可跨线程移动。
- 从其他线程停止正在运行的 processor：clone `abort_token()` 后调用 `request()`。等待
  终止与销毁仍在创建线程上执行；请求会中止绑定的内存队列，唤醒阻塞的回调和调用者。
  正常终止的等待完成后，队列中的输出可继续读取；销毁后调用 `request()` 为空操作。
- 若 `start` 在与 TSDuck 交互后失败，该宿主处于 `Failed` 状态且无法重用，应新建一个。

## 稳定性与局限

- `rustduck-sys::bridge::ffi` 的 owner 将原生 report、context 和已注册 handler
  保持至依赖对象销毁完成。原始 `tspy*` ABI 继续由调用者负责管理所有权。
- 旧 raw `LogCallback`、`PluginCallback` 及其构造函数已废弃，因为其声明与 TSDuck
  ABI 不一致，可能导致未定义行为。请使用 `Utf16` 回调类型和构造函数；safe bridge
  已使用修正后的原生回调契约。

- 仅支持 TSDuck 3.44.x。构建过程校验头文件的 major/minor，仓库 ABI 集成测试校验链接
  运行库的 major/minor；补丁版本依据兼容策略处理，不做精确相等校验。
- 分析器背后没有稳定的 TSDuck 公开 API：统计值通过版本匹配的适配器读取 TSDuck 文档化
  的 protected 子类状态。TSDuck 若改动这些字段，可能导致构建失败或上报数值变化。见
  [`TSAnalyzer`](https://docs.rs/rustduck/latest/rustduck/struct.TSAnalyzer.html)。
- TSDuck 的 callback-report ABI 不提供每个 report 的 userdata，因此每个进程只有一个
  forwarding destination。多个 report 可 clone 同一个 `ReportForwarder` 共用它；
  callback report 会拒绝 `AsyncReportConfig::timed_log`。

## 文档

- API 参考：<https://docs.rs/rustduck>
- 变更日志：[CHANGELOG_CN.md](CHANGELOG_CN.md)
- 仓库：<https://github.com/CyberKoo/rustduck>
- English: [README.md](README.md)

## 许可证

BSD-3-Clause，见 [LICENSE](LICENSE)。第三方声明（含 TSDuck 的 BSD 2-Clause
License）见 [THIRD-PARTY.md](THIRD-PARTY.md)。
