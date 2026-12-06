use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_core::bedrock::{self, Addon, CatalogPage, Installation, InstalledPack};

use crate::Route;
use crate::components::{
    Button, Icon, IconType, InstanceRow, ScrollArea, TabBar, TabItem, TextInput, VersionCard,
};
use crate::hooks::{use_dispatch, use_settings_snapshot};
use crate::launcher::off_ui_blocking;
use crate::theme::{colors, rounded, text_size};
use crate::ui::{fixed_grid, grid_columns_for_width};

#[derive(PartialEq)]
pub struct Bedrock;

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Play,
    Addons,
    Installed,
}

impl Component for Bedrock {
    fn render(&self) -> impl IntoElement {
        BedrockPanel {
            embedded: false,
            addons_only: false,
            search: String::new(),
            grid: true,
            width: 800.,
        }
    }
}

/// Shared instance details used by Instances and the legacy Bedrock route.
#[derive(PartialEq)]
pub(crate) struct BedrockPanel {
    pub(crate) embedded: bool,
    pub(crate) addons_only: bool,
    pub(crate) search: String,
    pub(crate) grid: bool,
    pub(crate) width: f32,
}

impl Component for BedrockPanel {
    fn render(&self) -> impl IntoElement {
        let dispatch = use_dispatch();
        let navigator = RouterContext::get();
        let key = use_settings_snapshot().settings.curseforge_api_key.clone();
        let api_key = use_state(move || key);
        let mut provider = use_state(|| true);
        let initial_section = if self.addons_only {
            Section::Addons
        } else {
            Section::Play
        };
        let section = use_state(move || initial_section);
        let query = use_state(String::new);
        let mut submitted = use_state(String::new);
        let mut page = use_state(|| 0usize);
        let results = use_state(|| None::<Result<CatalogPage, String>>);
        let loading = use_state(|| false);
        let mut selected = use_state(|| None::<Addon>);
        let busy = use_state(|| false);
        let status = use_state(String::new);
        let pending_import = use_state(|| None::<std::path::PathBuf>);
        let mut installations = use_state(Vec::<Installation>::new);

        use_hook(move || {
            // Keep download/import disabled until an installed edition is detected.
            spawn(async move {
                if let Ok(found) = bedrock::installations().await {
                    installations.set(found);
                }
            });
            if api_key
                .read()
                .as_ref()
                .is_some_and(|key| !key.trim().is_empty())
            {
                load_catalog(String::new(), 0, api_key, results, loading);
            }
        });

        let mut catalog = rect().vertical().width(Size::fill()).spacing(12.);
        match &*results.read() {
            Some(Ok(result)) => {
                catalog = catalog.child(note(&format!(
                    "{} catalog matches · {} importable on this page · CurseForge",
                    result.total,
                    result.hits.len()
                )));
                if result.hits.is_empty() {
                    catalog = catalog.child(note("No add-ons found. Try another search."));
                }
                for addon in &result.hits {
                    let detail = addon.clone();
                    catalog = catalog.child(
                        panel()
                            .horizontal()
                            .content(Content::Flex)
                            .cross_align(Alignment::Center)
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::flex(1.))
                                    .spacing(4.)
                                    .child(heading(&addon.title, 15.))
                                    .child(note(&format!(
                                        "By {} · {} downloads",
                                        addon.author, addon.downloads
                                    ))),
                            )
                            .child(
                                Button::new()
                                    .secondary()
                                    .text("Details")
                                    .on_press(move |_| selected.set(Some(detail.clone()))),
                            ),
                    );
                }
            }
            Some(Err(error)) => catalog = catalog.child(note(error)),
            None => {}
        }
        let next_enabled = results
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .is_some_and(|r| r.offset + 12 < r.total && (page() + 1) * 12 <= 9988);

        let mut content = rect()
            .vertical()
            .width(Size::fill())
            .spacing(18.)
            .maybe(!self.embedded, |content| {
                content
                    .padding(Gaps::new(12., 28., 28., 28.))
                    .child(heading("Instances · Bedrock", 24.))
            })
            .child(if self.addons_only {
                addon_tabs(section).into_element()
            } else {
                section_tabs(section).into_element()
            });

        if !status.read().is_empty() {
            let mut feedback = panel().child(note(&status.read()));
            if pending_import.read().is_some() {
                feedback = feedback.child(
                    Button::new()
                        .secondary()
                        .text("Retry import")
                        .enabled(!busy())
                        .on_press(move |_| retry_import(pending_import, busy, status)),
                );
            }
            content = content.child(feedback);
        }

        if section() == Section::Play {
            content = content
                .child(BedrockInstallations { search: self.search.clone(), name_desc: None, on_manage: None, grid: self.grid, width: self.width })
                .child(panel()
                    .child(heading("Make it yours", 16.))
                    .child(note("Find add-ons or import a .mcpack or .mcaddon file. Close Minecraft before importing, then enable packs in your world settings."))
                    .child(rect().vertical().spacing(10.)
                        .child(Button::new().secondary().text("Browse add-ons")
                            .on_press(move |_| { let mut section = section; section.set(Section::Addons); }))
                        .child(Button::new().secondary().text("Import file")
                            .enabled(!busy()).on_press(move |_| choose_local_pack(pending_import, busy, status)))))
                .child(panel()
                    .child(heading("Play together", 16.))
                    .child(note("Use OneClient parties to chat in the launcher. Join Bedrock worlds through Minecraft's Friends screen."))
                    .child(Button::new().secondary().text("Party & friends")
                        .on_press(move |_| dispatch.show_party())));
        }

        if section() == Section::Installed {
            content = content.child(InstalledAddons);
        }

        if section() == Section::Addons {
            content = content.child(addon_toolbar(
                provider(),
                busy(),
                EventHandler::new(move |value| {
                    provider.set(value);
                    selected.set(None);
                }),
                EventHandler::new(move |_| choose_local_pack(pending_import, busy, status)),
            ));

            if provider() {
                content = content.child(search_controls(
                    query,
                    loading(),
                    EventHandler::new(move |_| {
                        if loading() {
                            return;
                        }
                        submitted.set(query.read().clone());
                        page.set(0);
                        selected.set(None);
                        load_catalog(submitted.read().clone(), 0, api_key, results, loading);
                    }),
                ));
                content = content.child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .content(Content::Flex)
                        .cross_align(Alignment::Center)
                        .spacing(12.)
                        .child(rect().width(Size::flex(1.)).child(note(
                            "Browse installable Bedrock packs with an approved CurseForge API key.",
                        )))
                        .child(
                            Button::new()
                                .ghost()
                                .text("API settings")
                                .on_press(move |_| {
                                    let _ = navigator.push(Route::SettingsApis {});
                                }),
                        ),
                );
            } else {
                content = content.child(note("Explore a creator catalog, download a pack, then use Import file. These websites open in your browser."));
                for (name, description, url) in [
                    (
                        "CreativeMode",
                        "Add-ons, textures and community creations",
                        "https://creativemode.net/explore",
                    ),
                    (
                        "MCPEDL",
                        "Bedrock packs from independent creators",
                        "https://mcpedl.com/",
                    ),
                    (
                        "ModBay",
                        "Community add-ons and resource packs",
                        "https://modbay.org/",
                    ),
                    (
                        "BedrockBuddy",
                        "Discover Bedrock creations",
                        "https://bedrockbuddy.com/",
                    ),
                ] {
                    let mut status = status;
                    content = content.child(
                        panel()
                            .vertical()
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::fill())
                                    .spacing(4.)
                                    .child(heading(name, 15.))
                                    .child(note(description)),
                            )
                            .child(Button::new().secondary().text("Open website").on_press(
                                move |_| {
                                    if let Err(error) = open::that_detached(url) {
                                        status.set(format!("Could not open website: {error}"));
                                    }
                                },
                            )),
                    );
                }
            }

            if let Some(addon) = selected.read().clone() {
                let title = addon.title.clone();
                let project_url = addon.project_url.clone();
                let can_download = addon.allow_distribution;
                // Keep long provider descriptions from dominating the native page.
                let description: String = addon.description.chars().take(1800).collect();
                content = content.child(
                panel()
                    .child(heading(&title, 22.))
                    .child(note(&description))
                    .child(note(if can_download { "Check the creator's compatibility notes before enabling this pack." } else { "This creator does not allow third-party downloads. Open the project page to get the file from its creator." }))
                    .child(
                        rect()
                            .vertical()
                            .width(Size::fill())
                            .spacing(10.)
                            .child(
                                Button::new()
                                    .primary()
                                    .text(if busy() {
                                        "Downloading…"
                                    } else {
                                        "Download and import"
                                    })
                                    .enabled(can_download && !busy() && !installations.read().is_empty())
                                    .on_press(move |_| {
                                        import_addon(addon.clone(), api_key, pending_import, busy, status)
                                    }),
                            )
                            .child(Button::new().secondary().text("Project website").on_press(move |_| {
                                let mut status = status;
                                if let Err(error) = open::that_detached(&project_url) { status.set(format!("Could not open project website: {error}")); }
                            }))
                            .child(
                                Button::new()
                                    .secondary()
                                    .text("Close details")
                                    .on_press(move |_| selected.set(None)),
                            ),
                    ),
            );
            }
            if loading() && provider() {
                content = content.child(note("Loading add-ons…"));
            }
            if provider() {
                content = content.child(catalog).child(
                    rect()
                        .horizontal()
                        .spacing(10.)
                        .child(
                            Button::new()
                                .secondary()
                                .text("Previous")
                                .enabled(page() > 0 && !loading())
                                .on_press(move |_| {
                                    let previous = page().saturating_sub(1);
                                    page.set(previous);
                                    selected.set(None);
                                    load_catalog(
                                        submitted.read().clone(),
                                        previous,
                                        api_key,
                                        results,
                                        loading,
                                    );
                                }),
                        )
                        .child(
                            Button::new()
                                .secondary()
                                .text("Next")
                                .enabled(next_enabled && !loading())
                                .on_press(move |_| {
                                    let next = page() + 1;
                                    page.set(next);
                                    selected.set(None);
                                    load_catalog(
                                        submitted.read().clone(),
                                        next,
                                        api_key,
                                        results,
                                        loading,
                                    );
                                }),
                        ),
                );
            }
        }

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .overflow(Overflow::Clip)
            .child(
                ScrollArea::new()
                    .width(Size::fill())
                    .height(Size::fill())
                    .child(content),
            )
    }
}

/// Detects only installed Windows editions; rendering All never loads an add-on catalog.
#[derive(PartialEq)]
pub(crate) struct BedrockInstallations {
    pub(crate) search: String,
    pub(crate) name_desc: Option<bool>,
    pub(crate) on_manage: Option<EventHandler<()>>,
    pub(crate) grid: bool,
    pub(crate) width: f32,
}

impl Component for BedrockInstallations {
    fn render(&self) -> impl IntoElement {
        let mut installations = use_state(Vec::<Installation>::new);
        let mut detection = use_state(|| "Checking installed Minecraft editions…".to_string());
        let status = use_state(String::new);
        let selected = use_state(|| None::<String>);
        use_hook(move || {
            spawn(async move {
                match bedrock::installations().await {
                    Ok(found) => {
                        detection.set(if found.is_empty() {
                            "Install Minecraft for Windows through Xbox or Microsoft Store to play."
                                .into()
                        } else {
                            "Installed Windows editions · add-ons are managed in Minecraft".into()
                        });
                        installations.set(found);
                    }
                    Err(error) => detection.set(error),
                }
            });
        });
        edition_list(
            &installations.read(),
            &detection.read(),
            &self.search,
            self.name_desc,
            status,
            self.on_manage.clone(),
            selected,
            self.grid,
            self.width,
        )
    }
}

pub(crate) fn edition_matches(installation: &Installation, search: &str) -> bool {
    let search = search.trim().to_lowercase();
    search.is_empty()
        || format!("{} Bedrock Windows", installation.name)
            .to_lowercase()
            .contains(&search)
}

fn edition_list(
    installations: &[Installation],
    detection: &str,
    search: &str,
    name_desc: Option<bool>,
    mut status: State<String>,
    on_manage: Option<EventHandler<()>>,
    mut selected: State<Option<String>>,
    grid: bool,
    width: f32,
) -> Rect {
    let mut editions = rect().vertical().width(Size::fill()).spacing(12.);
    let mut filtered: Vec<_> = installations
        .iter()
        .filter(|edition| edition_matches(edition, search))
        .collect();
    if let Some(descending) = name_desc {
        filtered.sort_by_key(|edition| edition.name.to_lowercase());
        if descending {
            filtered.reverse();
        }
    }
    let chosen = selected.read().clone();
    let current = filtered
        .iter()
        .copied()
        .find(|edition| Some(&edition.aumid) == chosen.as_ref())
        .or_else(|| filtered.first().copied());
    let cards = filtered
        .iter()
        .map(|installation| {
            let preview = installation.name.contains("Preview");
            let active = current.is_some_and(|current| current.aumid == installation.aumid);
            let id = installation.aumid.clone();
            let on_press = move |_| selected.set(Some(id.clone()));
            if grid {
                VersionCard::for_bedrock(preview, installation.name.clone(), active, on_press)
                    .into_element()
            } else {
                InstanceRow::for_bedrock(preview, installation.name.clone(), active, on_press)
                    .into_element()
            }
        })
        .collect();
    let (max_width, height, gap) = if grid {
        (300., 150., 10.)
    } else {
        (480., 56., 8.)
    };
    editions = editions.child(fixed_grid(
        cards,
        grid_columns_for_width(width, max_width, gap),
        height,
        gap,
    ));
    if let Some(installation) = current {
        let installation = installation.clone();
        let preview = installation.name.contains("Preview");
        let mut actions = rect().horizontal().spacing(10.);
        actions = actions.child(
            Button::new()
                .primary()
                .text(if preview { "Play Preview" } else { "Play" })
                .on_press(move |_| match bedrock::launch(&installation) {
                    Ok(()) => status.set("Launch requested through Windows.".into()),
                    Err(error) => status.set(format!("Could not launch Minecraft: {error}")),
                }),
        );
        if let Some(manage) = on_manage {
            actions = actions.child(
                Button::new()
                    .secondary()
                    .text("Manage")
                    .on_press(move |_| manage.call(())),
            );
        }
        editions = editions.child(actions);
    }
    editions = editions.child(note(detection));
    if filtered.is_empty() && !search.is_empty() && !installations.is_empty() {
        editions = editions.child(note("No installed Bedrock editions match your search."));
    }
    if !status.read().is_empty() {
        editions = editions.child(note(&status.read()));
    }
    editions
}

#[derive(PartialEq)]
struct InstalledAddons;

impl Component for InstalledAddons {
    fn render(&self) -> impl IntoElement {
        let packs = use_state(|| None::<Result<Vec<InstalledPack>, String>>);
        let loading = use_state(|| false);
        use_hook(move || refresh_installed(packs, loading));
        rect().vertical().width(Size::fill()).spacing(12.)
            .child(rect().horizontal().width(Size::fill()).content(Content::Flex)
                .cross_align(Alignment::Center)
                .child(rect().width(Size::flex(1.)).child(heading("Installed add-ons", 18.)))
                .child(Button::new().secondary().text("Refresh").enabled(!loading())
                    .on_press(move |_| refresh_installed(packs, loading))))
            .child(note("Resource and behavior packs imported into Minecraft's libraries. Enable packs per world in Minecraft; world-only packs are not listed here. Bedrock uses add-ons, not Java .jar mods."))
            .child(installed_list(packs.read().as_ref(), loading()))
    }
}

fn refresh_installed(
    mut packs: State<Option<Result<Vec<InstalledPack>, String>>>,
    mut loading: State<bool>,
) {
    if loading() {
        return;
    }
    loading.set(true);
    spawn(async move {
        packs.set(Some(off_ui_blocking(bedrock::installed_packs).await));
        loading.set(false);
    });
}

fn installed_list(packs: Option<&Result<Vec<InstalledPack>, String>>, loading: bool) -> Rect {
    let mut list = rect().vertical().width(Size::fill()).spacing(10.);
    if loading {
        return list.child(note("Reading Minecraft pack libraries…"));
    }
    match packs {
        Some(Ok(packs)) if packs.is_empty() => list = list.child(panel().child(note("No imported packs found. Browse Add-ons or import a .mcpack / .mcaddon file to get started."))),
        Some(Ok(packs)) => for pack in packs {
            let path = pack.path.clone();
            list = list.child(panel().child(heading(&pack.name, 15.))
                .child(note(&format!("{} · v{} · {}", pack.kind, pack.version, pack.edition)))
                .child(Button::new().ghost().text("Open folder").on_press(move |_| { let _ = open::that_detached(&path); })));
        },
        Some(Err(error)) => list = list.child(note(error)),
        None => {},
    }
    list
}

fn load_catalog(
    query: String,
    page: usize,
    api_key: State<Option<String>>,
    mut results: State<Option<Result<CatalogPage, String>>>,
    mut loading: State<bool>,
) {
    if loading() {
        return;
    }
    loading.set(true);
    // Clear old results so a failed/slow search never looks like a successful new one.
    results.set(None);
    spawn(async move {
        let key = api_key.read().clone();
        results.set(Some(bedrock::search(&query, page, key.as_deref()).await));
        loading.set(false);
    });
}

fn import_addon(
    addon: Addon,
    api_key: State<Option<String>>,
    pending: State<Option<std::path::PathBuf>>,
    mut busy: State<bool>,
    mut status: State<String>,
) {
    if busy() {
        return;
    }
    busy.set(true);
    status.set(format!("Downloading {}…", addon.title));
    spawn(async move {
        let key = api_key.read().clone();
        match bedrock::download(&addon, key.as_deref()).await {
            Ok(path) => handoff_pack(path, pending, status).await,
            Err(error) => status.set(format!("Could not import add-on: {error}")),
        }
        busy.set(false);
    });
}

fn choose_local_pack(
    pending: State<Option<std::path::PathBuf>>,
    mut busy: State<bool>,
    mut status: State<String>,
) {
    if busy() {
        return;
    }
    busy.set(true);
    spawn(async move {
        if let Some(file) = rfd::AsyncFileDialog::new()
            .set_title("Import Bedrock add-on")
            .add_filter("Minecraft add-ons", &["mcpack", "mcaddon"])
            .pick_file()
            .await
        {
            match bedrock::import_local(file.path()).await {
                Ok(path) => handoff_pack(path, pending, status).await,
                Err(error) => status.set(error),
            }
        }
        busy.set(false);
    });
}

async fn handoff_pack(
    path: std::path::PathBuf,
    mut pending: State<Option<std::path::PathBuf>>,
    mut status: State<String>,
) {
    pending.set(Some(path.clone()));
    match off_ui_blocking(move || bedrock::import_pack(&path)).await {
        Ok(()) => {
            pending.set(None);
            status.set("Sent to Minecraft. Check its import result, then enable add-ons in world settings. Refresh Installed to see imported packs.".into());
        }
        Err(error) => status.set(format!("Pack saved for retry. {error}")),
    }
}

fn retry_import(
    pending: State<Option<std::path::PathBuf>>,
    mut busy: State<bool>,
    status: State<String>,
) {
    if busy() {
        return;
    }
    let Some(path) = pending.read().clone() else {
        return;
    };
    busy.set(true);
    spawn(async move {
        handoff_pack(path, pending, status).await;
        busy.set(false);
    });
}

fn addon_toolbar(
    provider: bool,
    busy: bool,
    select: EventHandler<bool>,
    import: EventHandler<()>,
) -> Rect {
    let select_other = select.clone();
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(12.)
        .child(
            TabBar::new()
                .width(Size::fill())
                .height(Size::px(38.))
                .spacing(20.)
                .tabs([
                    TabItem::new("CurseForge", provider).on_press(move |_| select.call(true)),
                    TabItem::new("More catalogs", !provider)
                        .on_press(move |_| select_other.call(false)),
                ]),
        )
        .child(
            Button::new()
                .secondary()
                .text("Import file")
                .enabled(!busy)
                .on_press(move |_| import.call(())),
        )
}

fn search_controls(query: State<String>, loading: bool, search: EventHandler<()>) -> Rect {
    let submit = search.clone();
    rect()
        .horizontal()
        .content(Content::Flex)
        .width(Size::fill())
        .cross_align(Alignment::Center)
        .spacing(10.)
        .child(
            TextInput::new(query)
                .width(Size::flex(1.))
                .height(Size::px(36.))
                .placeholder("Search Bedrock add-ons")
                .leading(
                    Icon::new(IconType::SearchMd)
                        .size(14.)
                        .color(colors::fg_secondary()),
                )
                .on_submit(move |_| submit.call(())),
        )
        .child(
            Button::new()
                .primary()
                .width(Size::px(100.))
                .height(Size::px(36.))
                .text("Search")
                .enabled(!loading)
                .on_press(move |_| search.call(())),
        )
}

fn panel() -> freya::prelude::Rect {
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(10.)
        .padding(Gaps::new_all(16.))
        .corner_radius(rounded(10.))
        .background(colors::component_bg())
}

fn addon_tabs(mut section: State<Section>) -> TabBar {
    TabBar::new()
        .height(Size::px(40.))
        .spacing(24.)
        .font_size(13.)
        .tabs([
            TabItem::new("Add-ons", section() == Section::Addons)
                .on_press(move |_| section.set(Section::Addons)),
            TabItem::new("Installed", section() == Section::Installed)
                .on_press(move |_| section.set(Section::Installed)),
        ])
}

fn section_tabs(mut section: State<Section>) -> TabBar {
    TabBar::new()
        .height(Size::px(40.))
        .spacing(24.)
        .font_size(13.)
        .tabs([
            TabItem::new("Play", section() == Section::Play)
                .on_press(move |_| section.set(Section::Play)),
            TabItem::new("Add-ons", section() == Section::Addons)
                .on_press(move |_| section.set(Section::Addons)),
            TabItem::new("Installed", section() == Section::Installed)
                .on_press(move |_| section.set(Section::Installed)),
        ])
}

fn heading(text: &str, size: f32) -> Element {
    label()
        .text(text.to_owned())
        .font_size(text_size(size))
        .font_weight(FontWeight::BOLD)
        .color(colors::fg_primary())
        .into_element()
}

fn note(text: &str) -> Element {
    label()
        .text(text.to_owned())
        .font_size(text_size(13.))
        .color(colors::fg_secondary())
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use freya_testing::prelude::*;
    use std::time::Duration;

    #[test]
    fn installed_edition_search_matches_release_preview_and_bedrock() {
        let release = Installation {
            name: "Minecraft for Windows".into(),
            aumid: "release-fixture".into(),
        };
        let preview = Installation {
            name: "Minecraft Preview".into(),
            aumid: "preview-fixture".into(),
        };
        assert!(edition_matches(&release, " BEDROCK "));
        assert!(edition_matches(&preview, "PREVIEW"));
        assert!(!edition_matches(&release, "preview"));
        assert!(!edition_matches(&preview, "dragon"));
        assert!(edition_matches(&release, ""));
    }

    #[test]
    fn installed_edition_manage_uses_local_callback_without_launching() {
        let app = || {
            let mut managed = consume_context::<State<bool>>();
            let status = use_state(String::new);
            edition_list(
                &[Installation {
                    name: "Minecraft for Windows".into(),
                    aumid: "fixture-never-launched".into(),
                }],
                "Installed Windows editions",
                "",
                Some(false),
                status,
                Some(EventHandler::new(move |_| managed.set(true))),
                use_state(|| None),
                true,
                640.,
            )
        };
        let (mut runner, managed) = TestingRunner::new(
            app,
            (640., 300.).into(),
            |runner| runner.provide_root_context(|| State::create(false)),
            1.,
        );
        runner.poll_n(Duration::ZERO, 3);
        let bounds = runner
            .find(|node, element| {
                Label::try_downcast(element)
                    .filter(|label| label.text.as_ref() == "Manage")
                    .map(|_| node.layout().area)
            })
            .expect("installed edition Manage action");
        runner.click_cursor((
            f64::from(bounds.origin.x + bounds.size.width / 2.),
            f64::from(bounds.origin.y + bounds.size.height / 2.),
        ));
        runner.poll_n(Duration::ZERO, 3);
        runner.run_in(|| assert!(*managed.peek()));
    }

    #[test]
    fn edition_cards_match_java_dimensions_and_select_preview_without_launching() {
        for (width, grid) in [
            (320., true),
            (640., true),
            (1000., true),
            (320., false),
            (1000., false),
        ] {
            let app = move || {
                let selected = consume_context::<State<Option<String>>>();
                let status = use_state(String::new);
                edition_list(
                    &[
                        Installation {
                            name: "Minecraft for Windows".into(),
                            aumid: "release-fixture".into(),
                        },
                        Installation {
                            name: "Minecraft Preview".into(),
                            aumid: "preview-fixture".into(),
                        },
                    ],
                    "Installed Windows editions",
                    "",
                    None,
                    status,
                    None,
                    selected,
                    grid,
                    width,
                )
            };
            let (mut runner, selected) = TestingRunner::new(
                app,
                (width, 600.).into(),
                |runner| runner.provide_root_context(|| State::create(None::<String>)),
                1.,
            );
            runner.poll_n(Duration::from_millis(25), 20);
            let bounds = runner
                .find(|node, element| {
                    Label::try_downcast(element)
                        .filter(|label| label.text.as_ref() == "Minecraft Preview")
                        .map(|_| node.layout().area)
                })
                .expect("Preview image card");
            assert!(
                bounds.min_x() >= 0. && bounds.max_x() <= width,
                "Card title clipped: {bounds:?}"
            );
            assert!(
                runner
                    .find(
                        |_, element| freya::elements::image::Image::try_downcast(element)
                            .filter(|image| image.image_handle.bytes.len() > 100_000)
                            .map(|_| ())
                    )
                    .is_some(),
                "Bundled card image must render offline"
            );
            runner.click_cursor((
                f64::from(bounds.origin.x + bounds.size.width / 2.),
                f64::from(bounds.origin.y + bounds.size.height / 2.),
            ));
            runner.poll_n(Duration::ZERO, 3);
            runner.run_in(|| assert_eq!(selected.peek().as_deref(), Some("preview-fixture")));
            assert!(
                runner
                    .find(|_, element| Label::try_downcast(element)
                        .filter(|label| label.text.as_ref() == "Play Preview")
                        .map(|_| ()))
                    .is_some()
            );
            if let Some(folder) = std::env::var_os("ONECLIENT_BEDROCK_SNAPSHOTS") {
                let folder = std::path::PathBuf::from(folder);
                std::fs::create_dir_all(&folder).unwrap();
                runner.render_to_file(folder.join(format!("bedrock-cards-{width:.0}-{grid}.png")));
            }
        }
    }

    #[test]
    fn installed_addons_show_pack_details_empty_and_error_states() {
        for state in [
            Ok(Vec::new()),
            Err("Could not read Minecraft's pack library.".to_string()),
            Ok(vec![InstalledPack {
                name: "Animal add-on".into(),
                version: "1.2.3".into(),
                kind: "Behavior pack",
                edition: "Release",
                path: std::path::PathBuf::from("fixture-never-opened"),
            }]),
        ] {
            let expected = match &state {
                Ok(packs) if packs.is_empty() => "No imported packs found.",
                Ok(_) => "Animal add-on",
                Err(_) => "Could not read Minecraft",
            }
            .to_string();
            let app = move || installed_list(Some(&state), false);
            let mut runner = TestingRunner::new(app, (640., 300.).into(), |_| {}, 1.).0;
            runner.poll_n(Duration::ZERO, 3);
            assert!(
                runner
                    .find(|_, element| Label::try_downcast(element)
                        .filter(|label| label.text.contains(&expected))
                        .map(|_| ()))
                    .is_some()
            );
        }
    }

    #[test]
    fn section_tabs_fit_and_switch_without_os_input() {
        for width in [320., 640., 1000.] {
            let app = || {
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new(12., 28., 28., 28.))
                    .child(section_tabs(consume_context::<State<Section>>()))
            };
            let (mut runner, section) = TestingRunner::new(
                app,
                (width, 100.).into(),
                |runner| runner.provide_root_context(|| State::create(Section::Play)),
                1.,
            );
            runner.poll_n(Duration::ZERO, 3);
            for (text, expected) in [
                ("Add-ons", Section::Addons),
                ("Installed", Section::Installed),
                ("Play", Section::Play),
            ] {
                let bounds = runner
                    .find(|node, element| {
                        Label::try_downcast(element)
                            .filter(|label| label.text.as_ref() == text)
                            .map(|_| node.layout().area)
                    })
                    .expect("section tab");
                assert!(bounds.origin.x >= 0. && bounds.origin.x + bounds.size.width <= width);
                assert!(bounds.size.height <= 30., "Tab text wrapped: {bounds:?}");
                runner.click_cursor((
                    f64::from(bounds.origin.x + bounds.size.width / 2.),
                    f64::from(bounds.origin.y + bounds.size.height / 2.),
                ));
                runner.poll_n(Duration::ZERO, 3);
                runner.run_in(|| assert!(*section.peek() == expected));
            }
        }
    }

    #[test]
    fn management_tabs_switch_without_a_second_play_page() {
        let app = || {
            rect()
                .width(Size::fill())
                .padding(22.)
                .child(addon_tabs(consume_context::<State<Section>>()))
        };
        let (mut runner, section) = TestingRunner::new(
            app,
            (320., 100.).into(),
            |runner| runner.provide_root_context(|| State::create(Section::Addons)),
            1.,
        );
        runner.poll_n(Duration::ZERO, 3);
        assert!(
            runner
                .find(|_, element| {
                    Label::try_downcast(element)
                        .filter(|l| l.text.as_ref() == "Play")
                        .map(|_| ())
                })
                .is_none()
        );
        for (text, expected) in [
            ("Installed", Section::Installed),
            ("Add-ons", Section::Addons),
        ] {
            let bounds = runner
                .find(|node, element| {
                    Label::try_downcast(element)
                        .filter(|l| l.text.as_ref() == text)
                        .map(|_| node.layout().area)
                })
                .expect("management tab");
            assert!(bounds.min_x() >= 22. && bounds.max_x() <= 298.);
            runner.click_cursor((bounds.center().x.into(), bounds.center().y.into()));
            runner.poll_n(Duration::ZERO, 3);
            runner.run_in(|| assert!(*section.peek() == expected));
        }
    }

    #[test]
    fn addon_toolbar_fits_with_page_padding() {
        for width in [320., 640., 1000.] {
            let app = || {
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new(12., 28., 28., 28.))
                    .child(addon_toolbar(
                        true,
                        false,
                        EventHandler::new(|_| {}),
                        EventHandler::new(|_| {}),
                    ))
            };
            let (mut runner, _) = TestingRunner::new(app, (width, 200.).into(), |_| {}, 1.);
            runner.poll_n(Duration::ZERO, 3);
            for text in ["CurseForge", "More catalogs", "Import file"] {
                let bounds = runner
                    .find(|node, element| {
                        Label::try_downcast(element)
                            .filter(|label| label.text.as_ref() == text)
                            .map(|_| node.layout().area)
                    })
                    .expect("provider control");
                assert!(
                    bounds.origin.x >= 28. && bounds.origin.x + bounds.size.width <= width - 28.,
                    "Clipped control: {text} {bounds:?}"
                );
                assert!(
                    bounds.size.height <= 30.,
                    "Wrapped control: {text} {bounds:?}"
                );
            }
        }
    }

    #[test]
    fn search_button_stays_visible_and_on_one_line() {
        for width in [320., 640., 1000.] {
            let app = || {
                let query = use_state(String::new);
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new_all(28.))
                    .child(search_controls(query, false, EventHandler::new(|_| {})))
            };
            let (mut runner, _) = TestingRunner::new(app, (width, 120.).into(), |_| {}, 1.);
            runner.poll_n(Duration::ZERO, 3);
            let bounds = runner
                .find(|node, element| {
                    Label::try_downcast(element)
                        .filter(|label| label.text.as_ref() == "Search")
                        .map(|_| node.layout().area)
                })
                .expect("Search button label");
            assert!(bounds.origin.x >= 28., "left edge: {bounds:?}");
            assert!(
                bounds.origin.x + bounds.size.width <= width - 28.,
                "right edge: {bounds:?}"
            );
            assert!(
                bounds.size.height <= 30.,
                "Search wrapped vertically: {bounds:?}"
            );
        }
    }

    #[test]
    fn search_enter_and_button_submit_current_text() {
        type Fixture = (State<String>, State<Vec<String>>);
        let app = || {
            let (query, mut submitted) = consume_context::<Fixture>();
            search_controls(
                query,
                false,
                EventHandler::new(move |_| {
                    submitted.write().push(query.read().clone());
                }),
            )
        };
        let (mut runner, (_, submitted)) = TestingRunner::new(
            app,
            (640., 120.).into(),
            |runner| {
                runner.provide_root_context(|| {
                    (
                        State::create(String::new()),
                        State::create(Vec::<String>::new()),
                    )
                })
            },
            1.,
        );
        runner.poll_n(Duration::ZERO, 3);
        // TestingRunner sends synthetic events into the offscreen renderer;
        // these never move the operating system cursor or type into an app.
        runner.click_cursor((30., 18.));
        runner.write_text("dragon");
        runner.press_key(Key::Named(NamedKey::Enter));
        runner.poll_n(Duration::ZERO, 3);
        let bounds = runner
            .find(|node, element| {
                Label::try_downcast(element)
                    .filter(|label| label.text.as_ref() == "Search")
                    .map(|_| node.layout().area)
            })
            .expect("Search button label");
        runner.click_cursor((
            f64::from(bounds.origin.x + bounds.size.width / 2.),
            f64::from(bounds.origin.y + bounds.size.height / 2.),
        ));
        runner.poll_n(Duration::ZERO, 3);
        runner.run_in(|| assert_eq!(&*submitted.peek(), &["dragon", "dragon"]));
    }
}
