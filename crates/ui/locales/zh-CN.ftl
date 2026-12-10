# 应用外壳

view-library = 游戏库
view-manage = 管理

sort-title = 标题
sort-recent = 最近添加
sort-runner = 运行器

section-switcher = 分区
action-add-game = 添加游戏
action-scan = 扫描
action-refresh = 刷新
search-games = 搜索游戏
label-sort = 排序
library-view = 游戏库视图
view-cards = 卡片
view-list = 列表

status-ready = 就绪
status-games = { $count } 个游戏
busy-loading-library = 正在加载游戏库…
busy-importing-dropped = 正在导入拖入的项目…
status-saved = 已保存
status-removed = 已从游戏库移除
status-log-cleared = 诊断日志已清空
status-preferences-saved = 偏好设置已保存
status-profiles-loaded = 配置档案已加载
status-profile-deleted = 已删除配置档案 { $id }
status-component-updated = 组件已更新
status-wine-prefix-deleted = 已删除 Wine 前缀 { $id }
status-wine-tool-started = Wine 工具已启动；未能确认启动
status-games-imported = 已导入 { $count } 个游戏
status-scan-finished = 扫描完成
status-unexpected-response = 意外的应用响应
status-failed = 无法完成：{ $error }
status-game-missing = 该游戏已不在游戏库中。
status-could-not-start = 无法启动 { $title }
feedback-could-not-start = 未能启动 { $title }
busy-starting-game = 正在启动 { $title }…
busy-saving = 正在保存…
busy-saving-preferences = 正在保存偏好设置…
busy-removing = 正在移除…
busy-reading-profiles = 正在读取配置档案…
toast-open-launch-log-failed = 无法打开启动日志
toast-no-launch-log = 此游戏尚未记录启动日志。

runner-native = 原生
runner-nwjs = NW.js
runner-umu = UMU
runner-external = 外部

window-minimize = 最小化
window-restore = 还原
window-maximize = 最大化
window-close = 关闭

# 游戏库

library-loading = 正在加载游戏库…
library-loading-description = 正在读取你的游戏。
library-refresh-failed = 无法刷新游戏库
action-retry = 重试
library-empty = 未找到游戏。请添加游戏或调整搜索条件。
badge-setup-needed = 需要设置
action-set-up-game = 设置 { $title }
action-play-game = 运行 { $title }
action-edit-game = 编辑 { $title }

# 添加游戏 / 游戏设置

editor-add-title = 添加游戏
editor-settings-title = 游戏设置
editor-entry-missing = 记录的启动项已不存在：{ $path }
section-identity = 基本信息
field-title = 标题
field-title-placeholder = 显示名称
field-entry = 启动项
desc-entry = 可执行文件、脚本、HTML 或文件夹。
placeholder-entry-path = /path/to/game
action-choose-entry = 选择游戏启动项
field-working-directory = 工作目录
desc-working-directory = 留空则使用启动项所在文件夹。
placeholder-optional = 可选
action-choose-working-directory = 选择工作目录
field-cover = 封面
desc-cover = 可选图片，或用于提取图标的 Windows EXE。
placeholder-cover = 可选图片或 .exe
action-choose-cover = 选择封面图片或 Windows EXE
filter-images-and-icons = 图片和 Windows 图标
section-launch = 启动
field-runner = 运行器
desc-runner = 在你更改之前根据启动项推断。
field-wine-prefix = Wine 前缀
desc-wine-prefix = 默认使用受管理的前缀。
prefix-default = 默认
field-external-command = 外部命令
desc-external-command = 不带路径的名称通过 PATH 解析。
placeholder-external-command = /usr/bin/program
action-choose-external-command = 选择外部命令
field-arguments = 参数
desc-arguments = 每行一个参数，按原样传入。
placeholder-arguments = --fullscreen
section-storage = 存储
field-profile = 配置档案
desc-profile-exists = 游戏创建的存档和配置。
desc-profile-missing = 游戏首次启动时创建。
action-open-profile-folder = 打开配置档案文件夹
section-maintenance = 维护
action-open-launch-log = 打开启动日志
action-remove-from-library = 从游戏库移除
tooltip-remove-from-library = 移除游戏库条目；文件会保留。
action-cancel = 取消
action-save = 保存
toast-open-profile-failed = 无法打开配置档案文件夹

# 扫描

scan-validation-bounds = 扫描深度必须为 0–16，排除规则最多 64 条。
scan-title = 扫描文件夹
placeholder-scan-path = /path/to/games
action-browse = 浏览…
label-depth = 深度
placeholder-exclusions = 排除正则表达式，每行一条
scan-scanning = 正在扫描文件夹…
scan-selected = 已选择 { $count } 个
action-import-count = 导入 { $count } 个
badge-already-imported = 已导入
action-close = 关闭
dialog-choose-games-folder = 选择游戏文件夹
busy-importing-selected = 正在导入所选游戏…

# 确认对话框与启动反馈

action-dismiss = 关闭
action-locate-entry = 定位启动项…
remove-component-title = 移除 { $component }？
remove-component-description = 将移除共享运行时文件。游戏、配置档案、存档和 Wine 前缀会保留。请先关闭使用此组件的游戏。
action-remove-component = 移除组件
remove-game-title = 移除 { $title }？
remove-game-description = 游戏库条目将被移除。游戏文件、配置档案和存档会保留。
action-remove = 移除
remove-prefix-title = 删除 Wine 前缀 { $id }？
remove-prefix-description = 路径：{ $directory }。这将永久删除该前缀的注册表、drive_c 以及其中的存档。GameManager 会检查由它启动的进程；在别处启动或清空环境后启动的进程仍可能正在使用它。
fallback-prefix-directory = 受管理的 Wine 前缀目录
action-delete-prefix = 删除前缀
remove-profile-title = 删除未关联的配置档案？
remove-profile-description = 路径：{ $path }。这将永久删除配置档案文件夹及其中的所有存档。
action-delete-profile = 删除配置档案

# 管理

manage-search-placeholder = 搜索设置
manage-no-matches = 没有匹配的管理页面。
manage-breadcrumb = 管理
manage-components-label = 组件
manage-components-description = 运行器、Wine 前缀和启动工具。
manage-python-label = Python
manage-python-description = 用于 Python 游戏的受管理解释器和虚拟环境。
manage-profiles-label = 配置档案
manage-profiles-description = 移除游戏后保留的存档和配置。
manage-maintenance-label = 维护
manage-maintenance-description = 数据文件夹、诊断日志和清理。
manage-settings-label = 设置
manage-settings-description = 游戏库、启动、扫描和窗口偏好设置。

section-shared-components = 共享组件
badge-installed = 已安装 · { $version }
action-update = 更新
action-repair = 修复
badge-not-installed = 未安装
action-install = 安装
section-wine-prefixes = Wine 前缀
label-default-prefix = 默认前缀
badge-ready = 就绪
badge-not-ready = 未就绪
action-create = 创建
action-winecfg = Winecfg
aria-configure-prefix = 使用 Winecfg 配置此前缀
action-run = 运行…
aria-run-in-prefix = 在此前缀中运行程序
action-delete = 删除
label-new-prefix = 新建前缀
placeholder-prefix-name = lowercase-name
aria-new-prefix-name = 新 Wine 前缀名称
error-prefix-exists = 已存在同名前缀。
dialog-choose-windows-program = 选择 Windows 程序
busy-starting-wine-tool = 正在启动 Wine 工具…
busy-installing-component = 正在安装组件…
busy-updating-component = 正在更新组件…
busy-preparing-default-prefix = 正在准备默认 Wine 前缀…
busy-preparing-prefix = 正在准备 Wine 前缀…
busy-starting-wine-configuration = 正在启动 Wine 配置…
busy-removing-component = 正在移除组件…
busy-deleting-wine-prefix = 正在删除 Wine 前缀…

section-runtime = 运行时
label-managed-python = 受管理的 Python
python-version = Python { $version } · uv { $uv }
action-install-python = 安装 Python
busy-installing-python = 正在安装 Python…

section-stored-profiles = 已存储的配置档案
aria-reload-profiles = 重新加载配置档案
profiles-empty = 还没有配置档案。
profile-unlinked = 未关联的配置档案
badge-linked = 已关联
badge-unlinked = 未关联
badge-folder-unavailable = 文件夹不可用
aria-delete-profile = 删除配置档案
size-unavailable = 大小不可用
busy-deleting-profile = 正在删除配置档案…

section-data-storage = 存储
label-data-directory = 数据目录
aria-open-data-folder = 打开数据文件夹
section-diagnostics = 诊断
label-diagnostic-log = 诊断日志
aria-open-log = 打开日志
action-clear-log = 清空日志
busy-clearing-log = 正在清空日志…
toast-open-folder-failed = 无法打开文件夹
status-open-failed = 无法打开 { $path }

# 设置

section-settings-launch = 启动
label-record-launch-output = 记录启动输出
desc-record-launch-output = 在游戏配置档案中保存运行器输出和启动诊断信息。
label-log-level = 日志级别
desc-log-level = 诊断日志的详细程度。
level-error = 错误
level-warning = 警告
level-info = 信息
level-debug = 调试
level-trace = 跟踪
section-scanning = 扫描
label-default-depth = 默认深度
desc-default-depth = 新扫描的起始深度；扫描对话框可以覆盖。
aria-decrease-depth = 减小默认深度
aria-increase-depth = 增大默认深度
section-window = 窗口
desc-title-bar-app = 由应用绘制。
desc-title-bar-restart = 重启 GameManager 以应用新的标题栏。
label-title-bar = 标题栏
badge-restart-to-apply = 重启后应用
badge-app-drawn = 应用绘制
badge-system = 系统
aria-draw-title-bar = 绘制标题栏
section-interface = 界面
label-language = 语言
desc-language = GameManager 界面的语言。
language-system = 跟随系统
language-english = English
language-chinese = 简体中文

# 启动报告

launch-process-started = 已启动 { $title } 的进程；未确认窗口
launch-handed-off = 已为 { $title } 启动 { $launcher }；未确认游戏启动
launch-exited-startup = { $title } 在启动期间退出（{ $status }）
launch-unconfirmed = 已启动 { $title } 的进程；无法确认启动状态
launcher-umu = UMU
launcher-generic = 启动器
actor-native = 游戏进程
actor-nwjs = NW.js
actor-umu = UMU
actor-external = 自定义命令
progress-downloading-percent = 正在下载 { $artifact }：{ $percent }%
progress-downloading = 正在下载 { $artifact }
feedback-launch-failed = 启动进程失败
feedback-launch-failed-message = { $title }：{ $actor }已退出（{ $status }）。
status-umu-session-ended = { $title } 的 UMU 会话已结束
feedback-launch-unclear = 启动状态不明
feedback-launch-unclear-message = 无法确定 { $title } 的启动退出状态：{ $error }
jobs-unexpected-snapshot = 意外的快照响应
