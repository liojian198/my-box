# PhoneBox · U3 桌面端基础设施设计

请在每题的 [Answer]: 后填写选项字母。选择 X 时请写明方案。

U3 按构建编号获取同一提交的 U2 产物，核验来源、摘要、架构和 C2 兼容性后同包交付。三平台都用最终安装包验证启动、配对、退出、强杀和重新打开。本次只确定设计，不发布安装包。

## Q1 首版桌面包面向哪些用户？

A. 只供指定测试人员内部联测。使用受限下载渠道，记录版本和校验摘要，按各平台安全要求签名。暂不安排公开分发。
B. 内部联测后准备公开下载。增加公开发布前的签名验证、macOS 公证、发布说明和回退包检查，缺少必要凭据时不公开发布。
X. Other (please specify)

[Answer]: A

## Q2 需要构建和验证哪些处理器架构？

A. Windows x64、Linux x64、macOS Apple 芯片（arm64）。首版共三种组合。
B. 在 A 的基础上增加 Intel Mac（x64），共四种组合。两种 Mac 架构分别验证桌面端和核心。
C. 在 B 的基础上增加 Windows arm64 和 Linux arm64，共六种组合，需要额外的构建和真机环境。
X. Other (please specify)

[Answer]: A

## Consolidated Summary Confirmation

生成基础设施设计文档前，请确认以上选择是否正确。

- Looks correct
- Request changes

[Answer]: Looks correct
