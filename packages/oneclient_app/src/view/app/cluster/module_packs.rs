use freya::prelude::*;
use oneclient_content::packages::{ContentType, LinkedArtifactInfo};
use oneclient_core::java_modules::{self, ModulePack};

use crate::components::Button;
use crate::hooks::{
    query_error, settled_or_loading, use_bisect, use_cluster, use_cluster_content, use_dispatch,
    use_game_snapshot,
};
use crate::launcher::{self, off_ui};
use crate::theme::{colors, rounded, text_size};

#[derive(Clone, PartialEq)]
enum InstallStatus {
    Idle,
    Working(ModulePack),
    Failed(ModulePack, String),
}

fn import_status(pack: ModulePack, result: Result<(), String>) -> InstallStatus {
    match result {
        Ok(()) => InstallStatus::Idle,
        Err(error) => InstallStatus::Failed(pack, error),
    }
}

#[derive(PartialEq)]
pub(super) struct ModulePacks {
    pub cluster_id: i64,
}

impl Component for ModulePacks {
    fn render(&self) -> impl IntoElement {
        let cluster_id = self.cluster_id;
        let cluster = use_cluster(cluster_id);
        let query = use_cluster_content(cluster_id, ContentType::Mod);
        let content = settled_or_loading(&query);
        let active = use_game_snapshot().is_active(cluster_id);
        let bisecting = use_bisect(cluster_id).is_some();
        let dispatch = use_dispatch();
        let expanded = use_state(|| false);
        let mut status = use_state(|| InstallStatus::Idle);
        use_side_effect_with_deps(&cluster_id, move |_| status.set(InstallStatus::Idle));

        let reason = cluster
            .as_ref()
            .map_or_else(
                || Some("Checking this instance…".into()),
                |cluster| java_modules::compatibility(cluster, active).err(),
            )
            .or_else(|| {
                bisecting.then(|| "Finish the mod conflict check before installing modules.".into())
            })
            .or_else(|| query_error(&query))
            .or_else(|| content.is_none().then(|| "Checking installed mods…".into()));
        let busy = matches!(*status.read(), InstallStatus::Working(_));
        let cards = [ModulePack::Baritone, ModulePack::Meteor]
            .into_iter()
            .map(|pack| {
                let installed = content
                    .as_ref()
                    .is_some_and(|items| pack_present(pack, items));
                let own_busy = *status.read() == InstallStatus::Working(pack);
                let error = match &*status.read() {
                    InstallStatus::Failed(failed, message) if *failed == pack => {
                        Some(message.clone())
                    }
                    _ => None,
                };
                let dispatch = dispatch.clone();
                pack_card(
                    pack,
                    installed,
                    own_busy,
                    reason.is_none() && !busy && !installed,
                    error,
                    move |_| install(cluster_id, pack, dispatch.clone(), status),
                )
            })
            .collect::<Vec<_>>();

        section(*expanded.read(), reason, cards, move |_| {
            let mut expanded = expanded;
            let next = !*expanded.read();
            expanded.set(next);
        })
    }

    fn render_key(&self) -> DiffKey {
        DiffKey::U64(self.cluster_id as u64)
    }
}

fn section(
    expanded: bool,
    reason: Option<String>,
    cards: Vec<Element>,
    toggle: impl Fn(Event<PressEventData>) + 'static,
) -> Element {
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(6.)
        .padding(Gaps::new(0., 0., 12., 0.))
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::Flex)
                .cross_align(Alignment::Center)
                .child(
                    rect().width(Size::flex(1.)).child(
                        label()
                            .text("Optional modules")
                            .font_size(text_size(14.))
                            .font_weight(FontWeight::MEDIUM),
                    ),
                )
                .child(
                    Button::new()
                        .small()
                        .ghost()
                        .text(if expanded { "Hide" } else { "Show modules" })
                        .on_press(toggle),
                ),
        )
        .maybe(expanded, |section| {
            section
                .child(note(
                    "Install once; configure gameplay modules in each mod’s own in-game menu.",
                    false,
                ))
                .maybe_child(reason.map(|reason| note(reason, false)))
                .children(cards)
                .child(note(
                    "Disable or remove installed modules in the Mods list below.",
                    false,
                ))
        })
        .into_element()
}

fn pack_card(
    pack: ModulePack,
    installed: bool,
    busy: bool,
    enabled: bool,
    error: Option<String>,
    install: impl Fn(Event<PressEventData>) + 'static,
) -> Element {
    let (title, description) = match pack {
        ModulePack::Baritone => ("Baritone", "Pathfinding and automation with # commands."),
        ModulePack::Meteor => (
            "Meteor",
            "AutoClicker, Reach, Velocity, Sprint and SafeWalk. In-game menu: Right Shift by default.",
        ),
    };
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(4.)
        .padding(Gaps::new_symmetric(10., 12.))
        .corner_radius(rounded(12.))
        .background(colors::page_elevated())
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::Flex)
                .cross_align(Alignment::Center)
                .spacing(8.)
                .child(
                    rect().width(Size::flex(1.)).child(
                        label()
                            .text(title)
                            .font_size(text_size(15.))
                            .font_weight(FontWeight::MEDIUM),
                    ),
                )
                .child(
                    Button::new()
                        .small()
                        .secondary()
                        .enabled(enabled)
                        .text(if busy {
                            "Installing…"
                        } else if installed {
                            "Installed"
                        } else {
                            "Install"
                        })
                        .on_press(install),
                ),
        )
        .child(note(description, false))
        .maybe_child(error.map(|message| note(message, true)))
        .into_element()
}

fn note(text: impl Into<String>, error: bool) -> Element {
    label()
        .width(Size::fill())
        .text(text.into())
        .font_size(text_size(12.))
        .color(if error {
            colors::danger()
        } else {
            colors::fg_secondary()
        })
        .into_element()
}

fn pack_present(pack: ModulePack, items: &[LinkedArtifactInfo]) -> bool {
    items.iter().any(|item| {
        [&item.cluster_file_name, &item.file_name]
            .iter()
            .any(|name| {
                let name = name.to_ascii_lowercase();
                match pack {
                    ModulePack::Baritone => name.starts_with("baritone"),
                    ModulePack::Meteor => name.starts_with("meteor-client"),
                }
            })
            || item.project_id.as_deref().is_some_and(|id| match pack {
                ModulePack::Baritone => id.eq_ignore_ascii_case("baritone"),
                ModulePack::Meteor => id.eq_ignore_ascii_case("meteor-client"),
            })
    })
}

fn install(
    cluster_id: i64,
    pack: ModulePack,
    dispatch: crate::Actions,
    mut status: State<InstallStatus>,
) {
    if matches!(*status.peek(), InstallStatus::Working(_)) {
        return;
    }
    status.set(InstallStatus::Working(pack));
    spawn_global(async move {
        let result = async {
            let state = launcher::state().map_err(|err| err.to_string())?;
            off_ui(async move {
                let path = java_modules::stage_download(&state, cluster_id, pack).await?;
                if let Err(error) = java_modules::validate_target(&state, cluster_id, pack).await {
                    let _ = java_modules::cleanup_staged(&path).await;
                    return Err(error);
                }
                Ok::<_, String>(path)
            })
            .await
        }
        .await;
        match result {
            Ok(path) => dispatch.import_local_files_with_result(
                cluster_id,
                vec![(path.clone(), ContentType::Mod)],
                move |result| {
                    if let Some(mut current) = status.try_write() {
                        *current = import_status(pack, result);
                    }
                    spawn_global(async move {
                        let _ =
                            off_ui(async move { java_modules::cleanup_staged(&path).await }).await;
                    });
                },
            ),
            Err(error) => {
                if let Some(mut current) = status.try_write() {
                    *current = InstallStatus::Failed(pack, error);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use freya_testing::prelude::*;
    use std::{cell::Cell, rc::Rc};

    fn fixture(width: f32, expanded: bool) -> TestingRunner {
        let app = move || {
            rect()
                .width(Size::fill())
                .height(Size::fill())
                .padding(16.)
                .background(colors::page())
                .color(colors::fg_primary())
                .child(section(
                    expanded,
                    None,
                    vec![
                        pack_card(ModulePack::Baritone, false, false, true, None, |_| {}),
                        pack_card(ModulePack::Meteor, false, false, true, None, |_| {}),
                    ],
                    |_| {},
                ))
        };
        let mut test = TestingRunner::new(app, Size2D::new(width, 640.), |_| {}, 1.).0;
        for _ in 0..4 {
            test.sync_and_update();
        }
        test
    }

    #[test]
    fn optional_modules_fit_narrow_and_wide_views() {
        for width in [320., 640., 1000.] {
            let mut test = fixture(width, true);
            let labels = test.find_many(|node, element| {
                Label::try_downcast(element)
                    .map(|label| (label.text.to_string(), node.layout().area))
            });
            assert!(labels.iter().any(|(text, _)| text == "Baritone"));
            assert!(labels.iter().any(|(text, _)| text == "Meteor"));
            for (text, bounds) in labels {
                assert!(
                    bounds.min_x() >= 15. && bounds.max_x() <= width - 15.,
                    "{text}: {bounds:?}"
                );
                assert!(
                    bounds.max_y() < 440.,
                    "Module section must leave room for the Mods list: {text}: {bounds:?}"
                );
            }
            if let Some(folder) = std::env::var_os("ONECLIENT_MODULE_SNAPSHOTS") {
                let folder = std::path::PathBuf::from(folder);
                std::fs::create_dir_all(&folder).expect("snapshot directory");
                test.render_to_file(folder.join(format!("optional-modules-{width:.0}.png")));
            }
        }
    }

    #[test]
    fn optional_modules_start_compact() {
        let test = fixture(320., false);
        assert!(
            test.find(|node, element| Label::try_downcast(element)
                .filter(|label| label.text.as_ref() == "Show modules")
                .map(|_| node.layout().area.max_y()))
                .is_some_and(|bottom| bottom < 60.)
        );
        assert!(
            test.find(|_, element| Label::try_downcast(element)
                .filter(|label| label.text.as_ref() == "Meteor"))
                .is_none()
        );
    }

    #[test]
    fn optional_modules_disabled_button_does_not_install() {
        for enabled in [false, true] {
            let calls = Rc::new(Cell::new(0));
            let recorded = calls.clone();
            let mut test = launch_test(move || {
                let recorded = recorded.clone();
                pack_card(
                    ModulePack::Baritone,
                    false,
                    false,
                    enabled,
                    None,
                    move |_| recorded.set(recorded.get() + 1),
                )
            });
            for _ in 0..4 {
                test.sync_and_update();
            }
            let area = test
                .find(|node, element| {
                    Label::try_downcast(element)
                        .filter(|label| label.text.as_ref() == "Install")
                        .map(|_| node.layout().area)
                })
                .unwrap();
            test.click_cursor((f64::from(area.center().x), f64::from(area.center().y)));
            test.sync_and_update();
            assert_eq!(calls.get(), usize::from(enabled));
        }
    }

    #[test]
    fn optional_modules_import_receipt_retains_failure() {
        assert!(
            matches!(import_status(ModulePack::Meteor, Err("Disk full".into())),
            InstallStatus::Failed(ModulePack::Meteor, error) if error == "Disk full")
        );
        assert!(matches!(
            import_status(ModulePack::Meteor, Ok(())),
            InstallStatus::Idle
        ));
        let test = launch_test(|| {
            pack_card(
                ModulePack::Meteor,
                false,
                false,
                true,
                Some("Disk full".into()),
                |_| {},
            )
        });
        assert!(
            test.find(|_, element| Label::try_downcast(element)
                .filter(|label| label.text.as_ref() == "Disk full"))
                .is_some()
        );
    }

    #[test]
    fn optional_modules_recognize_disabled_installed_files() {
        for pack in ModulePack::ALL {
            let item = LinkedArtifactInfo {
                hash: "fixture".into(),
                cluster_file_name: pack.metadata().file_name.into(),
                enabled: false,
                content_type: ContentType::Mod,
                file_name: pack.metadata().file_name.into(),
                size_bytes: None,
                project_id: None,
                version_id: None,
                display_name: None,
                display_version: None,
                provider: None,
                published_at: None,
                added_at: None,
                seen_status: Default::default(),
            };
            assert!(pack_present(pack, &[item]));
            let test = launch_test(move || pack_card(pack, true, false, false, None, |_| {}));
            assert!(
                test.find(|_, element| Label::try_downcast(element)
                    .filter(|label| label.text.as_ref() == "Installed"))
                    .is_some()
            );
        }
    }
}
