use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_core::bedrock::{self, Addon, CatalogPage, Installation};

use crate::Route;
use crate::components::{Button, Icon, IconType, ScrollArea, TextInput};
use crate::hooks::{use_dispatch, use_settings_snapshot};
use crate::theme::{colors, rounded, text_size};

#[derive(PartialEq)]
pub struct Bedrock;

impl Component for Bedrock {
    fn render(&self) -> impl IntoElement {
        let dispatch = use_dispatch();
        let navigator = RouterContext::get();
        let key = use_settings_snapshot().settings.curseforge_api_key.clone();
        let api_key = use_state(move || key);
        let mut provider = use_state(|| true);
        let query = use_state(String::new);
        let mut submitted = use_state(String::new);
        let mut page = use_state(|| 0usize);
        let results = use_state(|| None::<Result<CatalogPage, String>>);
        let loading = use_state(|| false);
        let mut selected = use_state(|| None::<Addon>);
        let busy = use_state(|| false);
        let status = use_state(String::new);
        let mut installations = use_state(Vec::<Installation>::new);
        let mut detection = use_state(|| "Checking installed Minecraft editions…".to_string());

        use_hook(move || {
            load_catalog(String::new(), 0, api_key, results, loading);
            spawn(async move {
                match bedrock::installations().await {
                    Ok(found) => {
                        detection.set(if found.is_empty() {
                            "Install Minecraft for Windows through Xbox or Microsoft Store to play.".into()
                        } else { "Uses your installed Minecraft for Windows. Packs are enabled in world settings after import.".into() });
                        installations.set(found);
                    }
                    Err(error) => detection.set(error),
                }
            });
        });

        let mut launchers = rect().horizontal().spacing(10.);
        for installation in installations.read().iter() {
            let name = installation.name.clone();
            let installation = installation.clone();
            let mut status = status;
            launchers = launchers.child(
                Button::new()
                    .primary()
                    .text(format!("Play {name}"))
                    .on_press(move |_| match bedrock::launch(&installation) {
                        Ok(()) => status.set("Launch requested through Windows.".into()),
                        Err(error) => status.set(format!("Could not launch Minecraft: {error}")),
                    }),
            );
        }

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
                            .child(heading(&addon.title, 17.))
                            .child(note(&format!(
                                "By {} · {} downloads",
                                addon.author, addon.downloads
                            )))
                            .child(
                                Button::new()
                                    .secondary()
                                    .text("View add-on")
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

        let mut content = rect().vertical().width(Size::fill()).spacing(18.)
            .padding(Gaps::new(0., 40., 40., 40.))
            .child(heading("Bedrock", 32.))
            .child(note("Onclent Plus · Java and Bedrock, together in one launcher"))
            .child(note(&detection.read()))
            .child(launchers)
            .child(rect().horizontal().spacing(10.)
                .child(Button::new().secondary().text("Import local add-on")
                    .enabled(!busy()).on_press(move |_| choose_local_pack(busy, status)))
                .child(Button::new().secondary().text("Party & friends")
                    .on_press(move |_| dispatch.show_party())))
            .child(note("Party & friends uses your OneClient account in the launcher. Join Bedrock friends and worlds through Minecraft's Play screen."))
            .child(panel().child(heading("Biome main menu", 17.))
                .child(note("Experimental original biome panorama theme. Import it, then enable it under Minecraft Settings → Global Resources. Native Play, Friends and Settings stay available. New Ore UI screens may ignore this theme."))
                .child(Button::new().secondary().text("Import biome theme").enabled(!busy())
                    .on_press(move |_| import_theme(busy, status))))
            .child(heading("Discover add-ons", 22.))
            .child(rect().horizontal().spacing(10.)
                .child(Button::new().secondary().text(if provider() { "CurseForge · selected" } else { "CurseForge" })
                    .on_press(move |_| provider.set(true)))
                .child(Button::new().secondary().text(if provider() { "More catalogs" } else { "More catalogs · selected" })
                    .on_press(move |_| { provider.set(false); selected.set(None); })))
            .child(note("CurseForge browsing needs an approved API key in Settings → APIs. Only importable .mcpack and .mcaddon files are listed. Imports use Windows' default Minecraft app."))
            .child(Button::new().secondary().text("Provider API settings")
                .on_press(move |_| { let _ = navigator.push(Route::SettingsApis {}); }));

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
        } else {
            content = content.child(note("Open a catalog, download an add-on from its creator, then choose Import local add-on. These catalogs currently have no approved API connection in Onclent Plus."));
            for (name, url) in [
                ("CreativeMode", "https://creativemode.net/explore"),
                ("MCPEDL", "https://mcpedl.com/"),
                ("ModBay", "https://modbay.org/"),
                ("BedrockBuddy", "https://bedrockbuddy.com/"),
            ] {
                let mut status = status;
                content = content.child(
                    panel().child(heading(name, 17.)).child(
                        Button::new()
                            .secondary()
                            .text("Open catalog website")
                            .on_press(move |_| {
                                if let Err(error) = open::that_detached(url) {
                                    status.set(format!("Could not open website: {error}"));
                                }
                            }),
                    ),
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
                            .horizontal()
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
                                        import_addon(addon.clone(), api_key, busy, status)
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
        if !status.read().is_empty() {
            content = content.child(note(&status.read()));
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
            Ok(path) => match bedrock::import_pack(&path) {
                Ok(()) => status.set("Sent to Minecraft. Wait for its import result, then enable the pack in your world's resource/behavior packs.".into()),
                Err(error) => status.set(format!("Downloaded to {}. Minecraft could not open it: {error}", path.display())),
            },
            Err(error) => status.set(format!("Could not import add-on: {error}")),
        }
        busy.set(false);
    });
}

fn choose_local_pack(mut busy: State<bool>, mut status: State<String>) {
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
                Ok(path) => match bedrock::import_pack(&path) {
                    Ok(()) => status.set("Sent to Minecraft. Check the in-game import result, then enable the pack in world settings.".into()),
                    Err(error) => status.set(format!("Could not open Minecraft: {error}")),
                },
                Err(error) => status.set(error),
            }
        }
        busy.set(false);
    });
}

fn import_theme(mut busy: State<bool>, mut status: State<String>) {
    if busy() {
        return;
    }
    busy.set(true);
    spawn(async move {
        // Generated from the reviewed original source in bedrock-theme/.
        let bytes = include_bytes!("../../../../../bedrock-theme/dist/onclent-plus-meadow.mcpack");
        let result = async {
            let path = bedrock::stage_embedded_pack(bytes, "mcpack").await?;
            bedrock::import_pack(&path)
        }
        .await;
        status.set(match result {
            Ok(()) => "Theme sent to Minecraft. After import, enable Onclent Plus — Meadow Menu in Settings → Global Resources. This theme is experimental; it does not add in-game parties.".into(),
            Err(error) => format!("Could not import theme: {error}"),
        });
        busy.set(false);
    });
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
    fn search_button_stays_visible_and_on_one_line() {
        for width in [320., 640., 1000.] {
            let app = || {
                let query = use_state(String::new);
                rect()
                    .width(Size::fill())
                    .padding(Gaps::new_all(16.))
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
            assert!(bounds.origin.x >= 16., "left edge: {bounds:?}");
            assert!(
                bounds.origin.x + bounds.size.width <= width - 16.,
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
