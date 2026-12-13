# rustduck

[![许可证](https://img.shields.io/badge/license-BSD--3--Clause-blue)](#许可证)
[![Rust](https://img.shields.io/badge/rust-1.85%2B-blue)](#环境要求)
[![TSDuck](https://img.shields.io/badge/TSDuck-3.44.x-informational)](#环境要求)

[English](README.md) · [简体中文](README_CN.md)

`rustduck` 是面向 [TSDuck](https://tsduck.io/) 3.44.x 的安全 Rust 绑定库。它将 TSDuck 的插件流水线、进程内 188 字节 MPEG-TS 内存队列、码流分析、PSI/SI 表读写与日志转发封装为类型化的 Rust 接口，所有可失败操作均返回 `Result`，原生句柄由内部统一管理。

本工作区包含 `rustduck`（对外门面）、`rustduck-core`（安全核心实现）、`rustduck-sys`（原始 FFI 与 CXX 桥接层），以及两个独立的纯 Rust 扩展包 `rustduck-ext-transport-stream` 与 `rustduck-ext-resync`。

## 环境要求

- Rust 1.85 及以上（edition 2024）。
- 编译环境与运行环境均需安装 TSDuck 3.44.x 的开发头文件及动态库。

当 TSDuck 安装在非标准路径时，可通过以下环境变量指定位置：

| 变量 | 说明 |
| --- | --- |
| `TSDUCK_PREFIX` | TSDuck 安装根目录（包含 `include/` 及 `lib/` 或 `lib64/`） |
| `TSDUCK_INCLUDE_DIR` | TSDuck 头文件目录 |
| `TSDUCK_LIBRARY_DIR` | TSDuck 动态库目录 |

设置上述任意变量后，构建脚本将直接按指定目录解析头文件和库文件，不再回退调用 `PATH` 中的 `tsconfig`，避免混用不同版本的安装。在输出 Cargo 链接指令前，构建脚本会校验路径与 `tsconfig` 输出不含控制字符，且 rpath 目录不含逗号。

## 安装

```toml
[dependencies]
rustduck = "1"
```

可编译运行的快速上手示例见 [docs.rs API 文档](https://docs.rs/rustduck/latest/rustduck/)。

## 功能概览

| 功能 | 主要类型 |
| --- | --- |
| 运行 TSDuck 插件处理链 | [`TSProcessor`](https://docs.rs/rustduck/latest/rustduck/struct.TSProcessor.html) |
| 多路输入源切换 | [`InputSwitcher`](https://docs.rs/rustduck/latest/rustduck/struct.InputSwitcher.html) |
| 进程内有界 188 字节 TS 包队列 | `MemoryInput` / `MemoryOutput` |
| 统计业务、PID、CA 描述符与码率 | [`TSAnalyzer`](https://docs.rs/rustduck/latest/rustduck/struct.TSAnalyzer.html) |
| 配置与转发 TSDuck 日志 | [`Report`](https://docs.rs/rustduck/latest/rustduck/struct.Report.html) / `ReportForwarder` |
| 解析与序列化 PSI/SI 表和段 | [`SectionFile`](https://docs.rs/rustduck/latest/rustduck/struct.SectionFile.html) + `DuckContext` |
| 监控进程与主机资源 | `SystemMonitor` |

### 可选纯 Rust 扩展

扩展包不依赖 TSDuck，既可通过 `rustduck` 的 Cargo feature 启用，也可单独引入。

| Feature | 默认 | 模块路径 | 说明 |
| --- | --- | --- | --- |
| `ext-transport-stream` | 关闭 | [`rustduck::ext::transport_stream`](https://docs.rs/rustduck/latest/rustduck/ext/transport_stream/) | 借用式 188 字节 TS 包解析、包头读取与符合 ISO/IEC 13818-1 的连续性检查 |
| `ext-resync` | 关闭 | [`rustduck::ext::resync`](https://docs.rs/rustduck/latest/rustduck/ext/resync/) | 面向 188 / 192 / 204 字节及自定义记录布局的有界重同步解码器（自动启用 `ext-transport-stream`） |

## 线程模型与生命周期

- 原生对象封装（`TSProcessor`、`InputSwitcher`、`SystemMonitor`、`TSAnalyzer`、`DuckContext`、`Report`、`SectionFile`）均为 `!Send + !Sync`，仅可在创建线程上操作。
- `MemoryInput`、`MemoryOutput` 与 `AbortToken` 实现了 `Send + Sync`，支持跨线程共享。
- 其他线程可通过克隆 `AbortToken` 并调用 `request()` 来唤醒阻塞中的内存队列并请求停止处理。在 `start()` 之前或期间发出的请求会在启动阶段继续生效，完成或销毁后的请求会被忽略；等待结束与对象销毁仍由创建线程负责。
- `TSProcessor::try_wait()` 借助内部原生等待线程以非阻塞方式检查处理是否结束。
- `TSProcessor` 或 `InputSwitcher` 正常结束后，绑定的输入队列会随之关闭以唤醒阻塞中的写入线程，输出队列中尚未读取的数据仍可继续读完。
- 调用 `SystemMonitor::wait_for_termination()` 前须先调用 `stop()`。
- 当 `start()` 在调用 TSDuck 后失败时，宿主进入 `HostState::Failed` 状态且不可再次启动，需重新创建实例。

## 兼容性与已知限制

- **TSDuck 版本范围**：当前仅支持 TSDuck 3.44.x。构建阶段会校验头文件的主次版本号，ABI 集成测试会校验运行时动态库的主次版本号。
- **分析器内部依赖**：TSDuck 仅通过 `ts::TSAnalyzer` 的 protected 成员暴露各 PID 和业务的详细统计项，`rustduck-sys` 通过版本匹配的 C++ 子类读取这些字段。若未来 TSDuck 修改相关成员布局，适配器需同步调整。
- **日志转发限制**：TSDuck 回调式日志的 C ABI 未提供单实例上下文指针，因此同一进程同时仅允许一个活跃的转发目标。多个 `Report` 可通过克隆同一个 `ReportForwarder` 共享转发目标；回调式日志不支持 `AsyncReportConfig::timed_log`。
- **安全桥接与原始 ABI**：`rustduck-sys::bridge::ffi` 中的封装句柄会确保原生日志、上下文和事件处理器在所有依赖对象销毁后再释放；`rustduck-sys::raw` 中的 `tspy*` 原始声明仍由调用方自行管理生命周期。旧版 `LogCallback`、`PluginCallback` 及其构造函数因与 TSDuck 实际 ABI 不符已标记废弃，请改用对应的 `Utf16` 声明。

## 文档与开发规范

- API 文档：<https://docs.rs/rustduck>
- 变更日志：[CHANGELOG_CN.md](CHANGELOG_CN.md)
- 代码仓库：<https://github.com/CyberKoo/rustduck>
- 开发与协作约定：[`AGENTS.md`](AGENTS.md) 与 [`docs/ai/`](docs/ai/)

## 许可证

本项目采用 BSD-3-Clause 许可证，详情见 [LICENSE](LICENSE)。第三方许可声明（含 TSDuck 的 BSD 2-Clause 许可证）见 [THIRD-PARTY.md](THIRD-PARTY.md)。
