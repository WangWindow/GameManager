//! The shipped Fluent catalogs parse and render in both languages.

use cpui::i18n::Translations;

fn translations() -> Translations {
    Translations::new()
        .add("en-US", include_str!("../locales/en-US.ftl"))
        .add("zh-CN", include_str!("../locales/zh-CN.ftl"))
}

#[test]
fn both_catalogs_are_complete_and_render_arguments() {
    assert_eq!(translations().check(), Vec::<String>::new());
    translations().install();

    assert!(cpui::i18n::set_language("en-US"));
    assert_eq!(
        cpui::t!("action-play-game", title = "Example").to_string(),
        "Play Example"
    );
    assert_eq!(cpui::t!("status-games", count = 1).to_string(), "1 game");
    assert_eq!(cpui::t!("status-games", count = 3).to_string(), "3 games");

    assert!(cpui::i18n::set_language("zh-CN"));
    assert_eq!(
        cpui::t!("action-play-game", title = "示例").to_string(),
        "运行 示例"
    );
    assert_eq!(cpui::t!("status-games", count = 2).to_string(), "2 个游戏");
    assert_eq!(
        cpui::t!("badge-installed", version = "1.2.3").to_string(),
        "已安装 · 1.2.3"
    );
}
