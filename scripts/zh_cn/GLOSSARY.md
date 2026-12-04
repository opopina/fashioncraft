# FashionCraft 简体中文翻译基准

## 行文规范
- 简体中文，界面风格，简洁；短标签和状态提示不加句号；命令后的「…」(U+2026) 保留。
- 中文句子用全角标点 ，。：；！？（）；「·」分隔符前后保留空格（同英文）。
- 中文与字母/数字之间加一个空格（"3D 服装"、"10 mm"、"导出 OBJ"）；百分数写 "50%"。
- `{}` 占位符原样保留、顺序不变。单位 mm/cm/m 不变。快捷键写法不变（Ctrl/Cmd+Z、Shift+点击、Alt+拖动、双击、右键单击、滚轮）。
- 产品名不翻：FashionCraft、Python、Substance、Blender、MakeHuman、Anny、OpenGL、DirectX、UV、OBJ、DXF、glTF、Gizmo。
- "the person"（面向智能体的说明里）→ 用户；"agent" → 智能体；Assistant → 助手。

## 术语表
| English | 中文 |
|---|---|
| pattern / 2D Pattern | 纸样 / 2D 纸样 |
| piece, panel（裁片） | 裁片 |
| garment | 服装 |
| board（2D 板面） | 板面 |
| draft（按尺寸出纸样） | 打版；draw（画图） | 绘制 |
| sew / sewing / seam / sewn | 缝合 / 缝纫 / 缝线 / 已缝合 |
| seam allowance | 缝份 |
| easing, ease | 归拔；余量 |
| topstitch(ing) | 明线 |
| stitch | 线迹（名词）/ 缝合（动词） |
| fabric | 面料 |
| grain | 布纹 |
| warp / weft / bias | 经向 / 纬向 / 斜向 |
| texture | 贴图 |
| graphic（印在裁片上的图案） | 图案 |
| trim（辅料：滚边、明线、拉链、纽扣等） | 辅料 |
| piping / binding / zipper / button / buttonhole | 滚边 / 包边 / 拉链 / 纽扣 / 扣眼 |
| avatar, mannequin | 人台 |
| drape | 垂坠 |
| simulate / simulation | 模拟 |
| pin | 固定针；pin（动词）固定；unpin 取消固定 |
| freeze | 冻结 |
| arrange / arrangement / arrangement points | 排布 / 排布点 |
| place / placement | 放置 / 摆放 |
| grading / grade rules / grade point / base size | 放码 / 放码规则 / 放码点 / 基础码 |
| size / size chart / measurements | 尺码 / 尺码表 / 尺寸 |
| points of measure (POM) | 测量点（POM） |
| internal line / internal shape | 内部线 / 内部形状 |
| dart / pleat / ruffle / gather | 省道 / 褶裥 / 荷叶边 / 抽褶 |
| strain / stress / pressure / tension | 应变 / 应力 / 压力 / 张力 |
| bending stiffness / shear / friction / damping | 弯曲刚度 / 剪切 / 摩擦 / 阻尼 |
| thickness / weight（g/m²） | 厚度 / 克重 |
| mesh / particle distance / retopology | 网格 / 粒子间距 / 重拓扑 |
| segment / edge / point / vertex / outline / curve / handle | 线段 / 边 / 点 / 顶点 / 轮廓 / 曲线 / 手柄 |
| on the fold / mirrored pair / Cut ×2 | 对折裁剪 / 镜像对 / 裁剪 ×2 |
| pose / rig / skeleton / joint / bone | 姿势 / 骨骼绑定 / 骨架 / 关节 / 骨骼 |
| keyframe / animation / take | 关键帧 / 动画 / 录制 |
| render / snapshot / screenshot | 渲染 / 快照 / 截图 |
| view / viewport / camera / orbit / pan / zoom | 视图 / 视口 / 相机 / 环绕 / 平移 / 缩放 |
| tool / inspector / command palette / shortcuts | 工具 / 属性面板 / 命令面板 / 快捷键 |
| undo / redo | 撤销 / 重做 |
| Home / Preferences / Settings | 主页 / 首选项 / 设置 |
| library / project / template / document | 库 / 项目 / 模板 / 文档 |
| AI agent / Assistant / model / provider / API key | 智能体 / 助手 / 模型 / 提供商 / API 密钥 |

## 第二轮补入的术语（界面里没走翻译函数的文字、状态栏消息）
| English | 中文 |
|---|---|
| profile / workspace profiles | 配置 / 工作区配置 |
| presentation（相机、光照、背景的舞台设置） | 演示 |
| theme / Light / Dark / overlay | 主题 / 浅色 / 深色 / 叠加显示 |
| anti-aliasing / ground plane / ground grid | 抗锯齿 / 地面 / 地面网格 |
| snap step / time step / iterations | 吸附步长 / 时间步长 / 迭代次数 |
| seam links | 缝线连接显示 |
| frame（动词）/ fit / fit all / reset view | 聚焦 / 适配 / 全部适配 / 重置视图 |
| align / centre / middle / across / down | 对齐 / 居中 / 中部 / 横向 / 纵向 |
| audit（缝线的检查） | 缝线检查 / 检查 |
| notch / slit（剪口的类型） | 剪口 / 直线（剪口） |
| intake width / construction / project（构造点） | 省量宽度 / 构造 / 投影 |
| contour / boundary / edge / outline | 轮廓 / 边界 / 边 / 轮廓 |
| hold（裁片的固定状态） | 固定 |
| eyedropper / palette | 吸管 / 调色板 |
| isolate / subdivide / locked in 2D | 隔离 / 细分 / 在 2D 中锁定 |
| steps/s | 步/秒 |

## 第二轮的写法约定
- `zh/*.tsv` 每行一条：`key|status|extra<TAB><英文原文><TAB><中文>`，按英文原文精确匹配，不依赖条目序号；`python3 -I scripts/zh_cn/fc_i18n_tools.py missing . scripts/zh_cn/zh` 列出尚未翻译、暂时显示英文的条目。
- 文字所在处没有 `Language` 值时：普通文字用 `i18n::tr_ui("…")`，带数值的用 `i18n::trf!("…{}…", x)`；译文写进 `zh/r2_*.tsv`，一行 `extra<TAB><英文原文><TAB><中文>`。
- 状态栏消息（`x.status = …`）在代码里保持英文，绘制时按模板翻译：只需在 TSV 里加一条以原格式字符串为键的译文（占位符写成 `{}`）。AI 智能体会直接读这段文字，所以不要在赋值处翻译。
- 模板的各个 `{}` 之间必须有文字：`{}{}` 无法匹配；某个值可能为空字符串的消息也匹配不上，遇到这两种情况拆成两条完整的消息。
- 键里可以有 `\n`（表示换行）；`trf!` 的花括号里可以直接写变量名（`{error}`）。

## 第三轮补入的术语（0.2.6 带来的界面文字，在 `zh/r3_026.tsv`）
| English | 中文 |
|---|---|
| dock / icon rail / flyout / pill | 停靠栏 / 图标栏 / 浮出面板 / 胶囊 |
| pin, unpin, pinned, floating（面板的停靠状态） | 停靠、取消停靠、已停靠、浮动（与裁片的“固定针”区分） |
| body comfort / X-ray / wireframe / thermal map | 身体舒适度 / X 光 / 线框 / 热力图 |
| hotspot / zone / comfort limit / over limit | 热点 / 分区 / 舒适限值 / 超出限值 |
| comfortable / tight / pinching | 舒适 / 偏紧 / 勒紧 |
| contact barrier / interface pressure / membrane | 接触屏障 / 界面压力 / 薄膜 |
| settled / at rest / settling | 已稳定 / 静止中 / 正在稳定 |
| playhead / marker | 播放头 / 标记 |
| welded / quads | 已焊接 / 四边形 |
| body proportions / target measurements / base body / front contour | 身体比例 / 目标尺寸 / 基础体型 / 前轮廓 |
| spend cap / provider | 花费上限 / 提供商 |

## 第三轮的写法约定
- 0.2.6 的 176 条按 `fc_i18n_tools.py missing` 列出的顺序放进一个文件；英文列直接取自 `missing` 的输出，以保证与表里的原文逐字一致。
- 公式里的符号名（`Σ max(0, P − limit)·A` 中的 `limit`）保留不译，在括号里说明；若把中文写进半角括号里，会违反“中文旁边用全角标点”的校验。
- 数字后面单独出现的名词（`{} vertices` 这样的计数词）译成“个顶点”“个三角形”，与状态栏模板里的写法一致。
