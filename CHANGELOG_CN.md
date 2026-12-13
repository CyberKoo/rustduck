# 变更日志

本文件记录 rustduck 的发布内容。

## [1.2.0] - 2026-12-14

### 新增

- 补充 `Standards::DTMB` 与 `Standards::DVBONLY` 以对齐 TSDuck 3.44 标准位掩码，`Standards::ALL` 包含全部已定义位。
- 新增 `Packet::discontinuity_indicator()`，并为 `PacketError` 和 `ContinuityError` 实现 `Display` 与 `std::error::Error`。

### 修复

- 同步 `TSProcessor` 启动、跨线程 `AbortToken` 取消、内部原生等待线程状态查询与宿主析构退出；启动前发出的取消请求在启动过程中保持生效，`TSProcessor::try_wait()` 在有限处理结束后返回 `WaitStatus::Stopped`。
- 将安全层 `MemoryInput` 与 `MemoryOutput` 迁移至注册在 `ts::PluginRepository` 中的私有 C++ `ts::InputPlugin` / `ts::OutputPlugin` 适配器，消除 TSDuck 事件注册表全局锁导致的实时流式死锁，并隔离原生插件事件。
- 在有序 `MemoryOutput::close()` 时保留已排队数据、按队列容量切分超大原生输出批、保留首个根因 `CallbackError`、在宿主正常终止时唤醒阻塞的 `MemoryInput` 生产者，并移除输入队列持锁期间的冗余 `Arc` 分配。
- 修复 `rustduck-sys` 回调分发器冲突检测并合并内存处理器对、校验 `CRC32::Validation` 枚举范围、对未对齐的 UTF-16 切片做安全对齐，以及确保原生 abort/terminate 异常在 CXX 边界被捕获。
- 拦截插件参数中的 `-I`/`-P`/`-O` 插件段切换、`U+FFFF` 分隔符、越界宿主数值选项、超出 16 位的 `Standards` 掩码以及文件路径中的内嵌 NUL 字符。
- 在 `TSAnalyzer` 中校验 PAT/PMT/CA 表有效性并保持多业务共享 PMT PID 的订阅。
- 在 UTF-16 解码中保留合法前导 `U+FEFF`，并要求 `SystemMonitor::wait_for_termination()` 在 `stop()` 之后调用。
- 使 `ext-transport-stream` 的包长度校验与连续性检查符合 ISO/IEC 13818-1，并修复 `ext-resync` 无缝布局切换丢首字节与满缓冲失步后的状态不变量。
- 在显式设置 `TSDUCK_PREFIX` / `TSDUCK_INCLUDE_DIR` / `TSDUCK_LIBRARY_DIR` 时与系统 `tsconfig` 隔离，拒绝 `-Wl,-rpath` 中的逗号，将 `compile_commands.json` 写入 `OUT_DIR`，追踪 `tsVersion.h` 变更并改进 MSVC C++20 兼容性。

## [1.1.0] - 2026-10-25

### 新增

- `LogCallbackUtf16`、`PluginCallbackUtf16`、`UChar` 及对应的 `tspyNewPy*Utf16` 构造函数提供 TSDuck 的实际回调 ABI。集成测试直接在已安装的 TSDuck 动态库上验证这些声明。
- `Standards::ALL` 和 `Standards::all()` 提供全部已定义标准位。`Error::ResourceExhausted` 报告有界进程资源耗尽。
- 通过 manifest lint、稳定工具链格式与 Clippy 检查、CI 和 Rust 1.85 检查执行现有安全与兼容性契约。

### 修复

- 原生 bridge owner 将 report、context 和已注册 handler 保持至依赖对象销毁完成，上游 bridge 句柄提前释放后，原有 safe 调用仍可正常使用。异步 report 在最后一个依赖 owner 释放后结束原生生命周期；原生构造失败时释放已持有的资源。
- Processor 停止令牌唤醒阻塞的内存输入和输出回调，覆盖启动期间进入的输入回调。正常终止的等待完成后解除队列关联，使后续请求保留仍可读取的输出。
- 原生日志和插件回调使用 TSDuck 的 UTF-16 指针类型，日志回调通过预期的 `void*` 返回通道返回空指针。
- 构建选择路径和 `tsconfig` 值在生成按行解析的 Cargo 指令前拒绝控制字符。
- 原生分析器在转换点对每种 `BitRate` 表示统一拒绝非有限和负数码率提示。
- 原生回写错误 reporter 在返回 C++ 前遏制 Rust panic。
- 重同步解码器在候选布局的确认窗口完整后至多检查一次，使未确认输入的搜索工作量保持线性；已同步输入的压缩搬移量同样保持线性。
- `Standards` 的补集结果只保留已定义位。raw 参数的 `Debug` 输出隐藏原生地址，事件码分配具有有限上界。

### 废弃

- `LogCallback`、`PluginCallback`、`tspyNewPySyncReport`、`tspyNewPyAsyncReport` 和 `tspyNewPyPluginEventHandler` 保留旧声明并标记废弃。这些回调声明与 TSDuck ABI 不一致，可能导致未定义行为。请迁移到 `Utf16` 回调类型和构造函数；旧声明仍保留该风险。

### 兼容性

- safe bridge、core 和 facade 保留 1.0.0 的接口签名及调用方式，继续支持 Rust 1.85 和 TSDuck 3.44.x。旧 raw 回调 API 保留签名以便迁移，并带有上述风险说明。

## [1.0.0] - 2026-09-11

rustduck 面向 TSDuck 3.44.x 的首个稳定版本。

### 新增

#### 绑定基础

- 面向 TSDuck 3.44.x 的安全 Rust 绑定。
- `rustduck-sys` 绑定 TSDuck Python API 使用的原生 `tspy*` C ABI，不嵌入或依赖 Python 运行时。
- `DuckContext` 的标准配置，以及 `SectionFile` 的二进制、XML、JSON section/table 操作。
- 通过 `SystemMonitor` 监控主机资源。

#### 处理与输入

- TSDuck processor 插件链的类型化配置和生命周期 API：`TSProcessor`、`ProcessorConfig`、原生插件选项、内存端点、仅请求式跨线程 `AbortToken`，以及创建线程上的终止轮询。
- 通过 `InputSwitcher` 提供类型化输入切换，以及原生或内存输入/输出配置。
- 有界的进程内 188 字节 MPEG-TS 内存端点：`MemoryInput`、`MemoryOutput`、背压或丢弃策略、close/abort 生命周期、共享接收缓冲区，以及显式队列/回调错误。

#### 码流分析

- 通过 `TSAnalyzer` 分析码流，提供 packet/PID/service 统计、码率信息、加扰状态和 CA 描述符。`TSAnalyzer::set_bitrate_hint()` 与 `BitRateConfidence` 提供以 188 字节包为基准、单位为 bit/s 的类型化码率提示。`BitRateConfidence::Override` 使提示优先于 TSDuck 基于 PCR 的估算；负数或非有限值返回 `InvalidArgument`。

#### 日志与诊断

- 通过 `Report`、`AsyncReportConfig`、null/stderr report、异步 report 和类型化 severity 过滤管理 TSDuck 日志。
- 通过 `ReportForwarder` 和 `Report::asynchronous_with_forwarder` 转发原生诊断。回调接收已解码消息和已验证的 `Severity`；callback panic 会被隔离，并可通过 `ReportForwarder::take_error()` 获取。

#### 可选纯 Rust 扩展

- `ext-transport-stream` 提供借用式 188 字节 packet 解析、header 访问和 payload continuity 检查。
- `ext-resync` 提供标准 188、192、204 字节 record 的有界分片流同步，并通过 `RecordResyncConfig` 和 `ResyncDecoder::new_record` 支持经过验证的任意 record layout。自定义 layout 可描述带四字节前缀的 208 字节 record；默认输出规范化的 188 字节 TS packet，也可保留完整 record，通过 `is_stalled()` 暴露有界搜索耗尽，并在关闭恢复时报告自定义 layout 同步丢失。

### 行为契约

- 所有可恢复的安全 API 失败均返回 `Result`；原生异常会在 FFI 边界被捕获。
- 原生 TSDuck owner 绑定其创建线程；内存端点和 `AbortToken::request()` 是支持跨线程使用的操作。
- 队列容量和提交 payload 必须是非零且为 `TS_PACKET_SIZE`（188 字节）整数倍的值。
- `ReportForwarder` 回调可运行在 TSDuck worker 或日志生产线程上，必须保持有界且不阻塞。
- TSDuck callback-report ABI 不提供每个 report 的 userdata。每个进程只有一个 forwarding destination；多个 report 可 clone 同一个 `ReportForwarder` 共用它。callback report 会拒绝 `AsyncReportConfig::timed_log`。
- resync 搜索存储有上限；`finish` 会丢弃末尾不完整输入，不会创建部分 transport-stream packet。
- `TSAnalyzer` 具有明确失败生命周期：reset 失败后 analyzer 不再可用，后续操作返回 `InvalidState`。

### 文档

- 将 `README.md` 与 `README_CN.md` 重写为精简首页，集中呈现快速开始、项目状态与范围、Cargo feature 表，以及 API 文档、变更日志和仓库链接；详细语义由 API 文档承载。
- 记录 `ext-*` crate 的独立纯 Rust 架构。
- 为 `crates/` 与 `ext/` 下的目录和各 crate 增加构建、分层与开发说明，并将各包的 `readme` 元数据链接到对应文件。
- 每个发布包均携带许可证正文和稳定的仓库链接，并支持 docs.rs 在未安装本机 TSDuck 的环境中构建文档。

### 验证

- 原生 report-forwarding 覆盖验证 callback 投递、callback panic 隔离、共享的进程级 destination 路由，以及异步 terminate 后清理。
- 重同步覆盖验证分片标准 layout 和 208/4 layout、规范化和保留输出、有界 stall、无效 layout、不完整 EOF 尾部、同步丢失和恢复。
- 原生 analyzer 覆盖验证 reset 行为及 PMT 条件访问描述符状态清理。

### 兼容性

- Rust 1.85 或更高版本。
- 已安装 TSDuck 3.44.x 开发头文件和运行库。
