# 天气控制本地依赖

由用户提供的 weather-control v0.4.0（Steam 27594712，原清单为 MIT）接入。原始压缩包 SHA-256 为 `a869b9c041cc71550d4e118a38d5a0c33f3394e19b47bf2d921978d6e84bb47f`。

原包中的四个模块（mem、weather、special_weather、layout_consts）保留原始文件。native_call 使用本工具箱的版本，内含限定于原版火雨的施法请求和闪光条件核验。flight.rs 仅核对新的熔岩魔像火球是否朝预览目标下落。工具箱通过 lib.rs 暴露的天气专用接口调用。命令行、独立 EXE、道具发放、个人采样和游戏目录文件均未打包。世界核对、互斥、倒计时、撤销临时覆盖和界面在主工程维护。
