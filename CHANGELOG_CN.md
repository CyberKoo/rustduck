# 变更日志

本文件记录 rustduck 的发布内容。

## [1.0.0] - 2026-09-11

rustduck 面向 TSDuck 3.44.x 的首个稳定版本。

### 新增

#### 绑定基础

- 面向 TSDuck 3.44.x 的安全 Rust 绑定。
- `rustduck-sys` 绑定 TSDuck Python API 使用的原生 `tspy*` C ABI，不嵌入或依赖
  Python 运行时。
- `DuckContext` 的标准配置，以及 `SectionFile` 的二进制、XML、JSON
  section/table 操作。
- 通过 `SystemMonitor` 监控主机资源。

#### 处理与输入

- TSDuck processor 插件链的类型化配置和生命周期 API：`TSProcessor`、
  `ProcessorConfig`、原生插件选项、内存端点、仅请求式跨线程 `AbortToken`，以及
  创建线程上的终止轮询。
- 通过 `InputSwitcher` 提供类型化输入切换，以及原生或内存输入/输出配置。
- 有界的进程内 188 字节 MPEG-TS 内存端点：`MemoryInput`、`MemoryOutput`、
  背压或丢弃策略、close/abort 生命周期、共享接收缓冲区，以及显式队列/回调错误。

#### 码流分析

- 通过 `TSAnalyzer` 分析码流，提供 packet/PID/service 统计、码率信息、加扰状态和
  CA 描述符。`TSAnalyzer::set_bitrate_hint()` 与 `BitRateConfidence` 提供以 188 字节包
  为基准、单位为 bit/s 的类型化码率提示。`BitRateConfidence::Override` 使提示优先于
  TSDuck 基于 PCR 的估算；负数或非有限值返回 `InvalidArgument`。

#### 日志与诊断

- 通过 `Report`、`AsyncReportConfig`、null/stderr report、异步 report 和类型化
  severity 过滤管理 TSDuck 日志。
- 通过 `ReportForwarder` 和 `Report::asynchronous_with_forwarder` 转发原生诊断。
  回调接收已解码消息和已验证的 `Severity`；callback panic 会被隔离，并可通过
  `ReportForwarder::take_error()` 获取。

#### 可选纯 Rust 扩展

- `ext-transport-stream` 提供借用式 188 字节 packet 解析、header 访问和 payload
  continuity 检查。
- `ext-resync` 提供标准 188、192、204 字节 record 的有界分片流同步，并通过
  `RecordResyncConfig` 和 `ResyncDecoder::new_record` 支持经过验证的任意 record
  layout。自定义 layout 可描述带四字节前缀的 208 字节 record；默认输出规范化的
  188 字节 TS packet，也可保留完整 record，通过 `is_stalled()` 暴露有界搜索耗尽，
  并在关闭恢复时报告自定义 layout 同步丢失。

### 行为契约

- 所有可恢复的安全 API 失败均返回 `Result`；原生异常会在 FFI 边界被捕获。
- 原生 TSDuck owner 绑定其创建线程；内存端点和 `AbortToken::request()` 是支持跨线程
  使用的操作。
- 队列容量和提交 payload 必须是非零且为 `TS_PACKET_SIZE`（188 字节）整数倍的值。
- `ReportForwarder` 回调可运行在 TSDuck worker 或日志生产线程上，必须保持有界且不阻塞。
- TSDuck callback-report ABI 不提供每个 report 的 userdata。每个进程只有一个
  forwarding destination；多个 report 可 clone 同一个 `ReportForwarder` 共用它。
  callback report 会拒绝 `AsyncReportConfig::timed_log`。
- resync 搜索存储有上限；`finish` 会丢弃末尾不完整输入，不会创建部分 transport-stream
  packet。
- `TSAnalyzer` 具有明确失败生命周期：reset 失败后 analyzer 不再可用，后续操作返回
  `InvalidState`。

### 文档

- 将 `README.md` 与 `README_CN.md` 重写为精简首页，集中呈现快速开始、项目状态与
  范围、Cargo feature 表，以及 API 文档、变更日志和仓库链接；详细语义由 API 文档
  承载。
- 记录 `ext-*` crate 的独立纯 Rust 架构。
- 为 `crates/` 与 `ext/` 下的目录和各 crate 增加构建、分层与开发说明，并将各包的
  `readme` 元数据链接到对应文件。
- 每个发布包均携带许可证正文和稳定的仓库链接，并支持 docs.rs 在未安装本机 TSDuck
  的环境中构建文档。

### 验证

- 原生 report-forwarding 覆盖验证 callback 投递、callback panic 隔离、共享的进程级
  destination 路由，以及异步 terminate 后清理。
- 重同步覆盖验证分片标准 layout 和 208/4 layout、规范化和保留输出、有界 stall、无效
  layout、不完整 EOF 尾部、同步丢失和恢复。
- 原生 analyzer 覆盖验证 reset 行为及 PMT 条件访问描述符状态清理。

### 兼容性

- Rust 1.85 或更高版本。
- 已安装 TSDuck 3.44.x 开发头文件和运行库。
