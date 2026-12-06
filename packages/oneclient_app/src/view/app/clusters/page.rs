use std::path::PathBuf;

use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_common::domain::GameLoader;
use oneclient_common::{VersionKey, parse_mc_version};
use oneclient_core::bedrock::{self, Installation};
use oneclient_core::clusters::Cluster;
use oneclient_core::settings::ViewLayout;

use crate::components::ClusterMenuTarget;
use crate::components::{
    ART_PREVIEW_EDGE, Button, Dropdown, DynamicArt, FilterMenu, FilterOption, Icon, IconType,
    InstanceRow, OverlayPopup, ScrollArea, Segment, SegmentedControl, TabBar, TabItem, TextInput,
    VersionCard, open_folder_button,
};
use crate::hooks::{
    settled_or_loading, use_active_cluster_id, use_clusters, use_dispatch, use_game_snapshot,
    use_launcher, use_version_metadata, use_view_state,
};
use crate::i18n::{t, tf};
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::ui::{
    border_all_color, fixed_grid, grid_columns_for_width, last_played_label, window_logical_size,
};
use crate::utils::{
    ClusterGroups, GridSelection, ReleaseLine, default_line, default_loader, default_version_key,
    format_duration, line_title, resolve_cluster, sort_clusters_for_home, split_clusters,
};
use crate::view::app::bedrock::{BedrockPanel, edition_matches};
use crate::view::app::clusters::CreateInstanceModal;
use crate::view::app::{launch_button_state, launch_syncing, use_shared_dir_taken};

const PAGE_PADDING: Gaps = Gaps::new(12., 28., 28., 28.);
const COLUMN_GAP_PX: f32 = 24.;
const CARD_GAP_PX: f32 = 10.;
const ROW_GAP_PX: f32 = 8.;
const CARD_HEIGHT_PX: f32 = 150.;
const ROW_HEIGHT_PX: f32 = 56.;
const MAX_CARD_WIDTH_PX: f32 = 300.;
const MAX_ROW_WIDTH_PX: f32 = 480.;
const SIDEBAR_WIDTH_PX: f32 = 360.;
const COMPACT_SIDEBAR_WIDTH_PX: f32 = 300.;
const COMPACT_BELOW_PX: f32 = 1000.;
const INLINE_SEARCH_MIN_PX: f32 = 1000.;
const SEARCH_WIDTH_PX: f32 = 220.;
const TOOLBAR_HEIGHT_PX: f32 = 44.;
const ART_MAX_HEIGHT_PX: f32 = 200.;
const ART_MIN_SIDEBAR_PX: f32 = 420.;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Filter {
    All,
    OneClient,
    Custom,
    Modpacks,
    Bedrock,
}

impl Filter {
    pub(crate) const ALL: [Filter; 5] = [
        Filter::All,
        Filter::OneClient,
        Filter::Custom,
        Filter::Modpacks,
        Filter::Bedrock,
    ];

    pub(crate) fn shows(self, section: Filter) -> bool {
        self == Filter::All || self == section
    }

    pub(crate) fn of(cluster: &Cluster) -> Self {
        if !cluster.is_isolated() {
            Filter::OneClient
        } else if cluster.linked_modpack_hash.is_some() {
            Filter::Modpacks
        } else {
            Filter::Custom
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Filter::All => t("oneclient.clusters.page.filter.all"),
            Filter::OneClient => "OneClient",
            Filter::Custom => t("oneclient.clusters.page.filter.custom"),
            Filter::Modpacks => t("oneclient.clusters.page.filter.modpacks"),
            Filter::Bedrock => "Bedrock",
        }
    }
}

pub(crate) fn cluster_matches(cluster: &Cluster, loaders: &[String], needle: &str) -> bool {
    (loaders.is_empty() || loaders.contains(&cluster.mc_loader.to_string()))
        && (needle.is_empty()
            || format!(
                "{} {} {}",
                cluster.name, cluster.mc_version, cluster.mc_loader
            )
            .to_lowercase()
            .contains(needle))
}

pub(crate) fn loader_options(clusters: &[Cluster]) -> Vec<String> {
    let mut loaders: Vec<String> = clusters.iter().map(|c| c.mc_loader.to_string()).collect();
    loaders.sort();
    loaders.dedup();
    loaders
}

pub(crate) fn recent_line_heads(groups: &ClusterGroups) -> Vec<Cluster> {
    sort_clusters_for_home(
        groups
            .values()
            .rev()
            .filter_map(|g| sort_clusters_for_home(g.clone()).into_iter().next())
            .collect(),
    )
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Sort {
    RecentFirst,
    OldestFirst,
    NameAsc,
    NameDesc,
}

impl Sort {
    const ALL: [Sort; 4] = [
        Sort::RecentFirst,
        Sort::OldestFirst,
        Sort::NameAsc,
        Sort::NameDesc,
    ];

    fn label(self) -> &'static str {
        match self {
            Sort::RecentFirst => t("oneclient.clusters.page.sort.recent"),
            Sort::OldestFirst => t("oneclient.clusters.page.sort.oldest"),
            Sort::NameAsc => t("oneclient.clusters.page.sort.name_asc"),
            Sort::NameDesc => t("oneclient.clusters.page.sort.name_desc"),
        }
    }
}

#[derive(PartialEq)]
pub struct Clusters;

impl Component for Clusters {
    fn render(&self) -> impl IntoElement {
        let mut editions = use_state(Vec::<Installation>::new);
        let mut detection = use_state(|| "Checking installed Minecraft editions…".to_string());
        let mut show_addons = use_state(|| false);
        use_hook(move || {
            spawn(async move {
                match bedrock::installations().await {
                    Ok(found) => {
                        detection.set(if found.is_empty() {
                            "Install Minecraft for Windows through Xbox or Microsoft Store to play Bedrock.".into()
                        } else { String::new() });
                        editions.set(found);
                    }
                    Err(error) => detection.set(error),
                }
            });
        });
        let clusters_query = use_clusters();
        let active_id = use_active_cluster_id();
        let show_create = use_state(|| false);
        let mut selected = use_state(|| None::<GridSelection>);
        let mut selected_cluster = use_state(|| None::<i64>);
        let filter = use_state(|| Filter::All);
        let query = use_state(String::new);
        let loaders = use_state(Vec::<String>::new);
        let sort = use_state(|| Sort::RecentFirst);
        let layout = use_view_state("clusters").layout;
        let mut body_width =
            use_state(|| window_logical_size().width - PAGE_PADDING.left() - PAGE_PADDING.right());

        let clusters = settled_or_loading(&clusters_query).unwrap_or_default();

        let (groups, instances) = split_clusters(&clusters);
        let active_cluster = active_id
            .read()
            .and_then(|id| clusters.iter().find(|c| c.id == id).cloned());

        let (packs, custom): (Vec<&Cluster>, Vec<&Cluster>) = instances
            .iter()
            .partition(|c| c.linked_modpack_hash.is_some());
        let active_filter = *filter.read();
        let needle = query.read().trim().to_lowercase();
        let picked_loaders = loaders.read().clone();
        let matches = |c: &Cluster| cluster_matches(c, &picked_loaders, &needle);
        let sort_by = *sort.read();

        let line_heads = recent_line_heads(&groups);
        let shown_lines: Vec<ReleaseLine> =
            shown(&line_heads.iter().collect::<Vec<_>>(), sort_by, |c| {
                active_filter.shows(Filter::OneClient)
                    && ReleaseLine::for_cluster(c).is_some_and(|l| groups[&l].iter().any(matches))
            })
            .into_iter()
            .filter_map(ReleaseLine::for_cluster)
            .collect();
        let shown_custom = shown(&custom, sort_by, |c| {
            active_filter.shows(Filter::Custom) && matches(c)
        });
        let shown_packs = shown(&packs, sort_by, |c| {
            active_filter.shows(Filter::Modpacks) && matches(c)
        });

        let shown_bedrock = visible_editions(
            &editions.read(),
            active_filter,
            &picked_loaders,
            &needle,
            sort_by,
        );
        let visible = visible_selections(&shown_lines, &shown_custom, &shown_packs, &shown_bedrock);
        let preferred = (*selected.read()).or_else(|| match active_cluster.as_ref() {
            Some(c) if c.is_isolated() => Some(GridSelection::Instance(c.id)),
            _ => default_line(&groups, active_cluster.clone()).map(GridSelection::Line),
        });
        let current = reconcile_selection(preferred, &visible);
        if *selected.read() != current {
            selected.set(current);
        }
        let line = match current {
            Some(GridSelection::Line(line)) => Some(line),
            _ => None,
        };
        let clusters_for_line = line
            .and_then(|line| groups.get(&line).cloned())
            .unwrap_or_default();
        if line.is_some() && selected_cluster.read().is_none() {
            selected_cluster.set(default_line_cluster(
                &clusters_for_line,
                active_cluster.as_ref(),
            ));
        }
        let cluster = selected_cluster
            .read()
            .and_then(|id| clusters_for_line.iter().find(|c| c.id == id).cloned())
            .or_else(|| clusters_for_line.first().cloned());
        let instance = match current {
            Some(GridSelection::Instance(id)) => instances.iter().find(|c| c.id == id).cloned(),
            _ => None,
        };
        let bedrock_selection = match current {
            Some(GridSelection::Bedrock(preview)) => shown_bedrock
                .iter()
                .find(|e| is_preview(e) == preview)
                .cloned(),
            _ => None,
        };
        let body_w = *body_width.read();
        let sidebar_w = if body_w < COMPACT_BELOW_PX {
            COMPACT_SIDEBAR_WIDTH_PX
        } else {
            SIDEBAR_WIDTH_PX
        };
        let has_sidebar = current.is_some();
        let main_w = if has_sidebar {
            body_w - sidebar_w - COLUMN_GAP_PX
        } else {
            body_w
        };
        let grid = *layout.read() == ViewLayout::Grid;
        let (columns, item_height, gap) = if grid {
            (
                grid_columns_for_width(main_w, MAX_CARD_WIDTH_PX, CARD_GAP_PX),
                CARD_HEIGHT_PX,
                CARD_GAP_PX,
            )
        } else {
            (
                grid_columns_for_width(main_w, MAX_ROW_WIDTH_PX, ROW_GAP_PX),
                ROW_HEIGHT_PX,
                ROW_GAP_PX,
            )
        };
        let inline_search = body_w >= INLINE_SEARCH_MIN_PX;
        let available_loaders = loader_options(&clusters);
        let filters = rect()
            .horizontal()
            .spacing(8.)
            .child(filter_menu(&available_loaders, loaders, sort))
            .child(layout_toggle(layout))
            .into_element();
        let nothing_shown = visible.is_empty();
        let active_cluster = clusters
            .iter()
            .find(|c| Some(c.id) == *active_id.read())
            .cloned();
        let line_cards: Vec<Element> = shown_lines
            .iter()
            .map(|&line| {
                let list = &groups[&line];
                let item = GridSelection::Line(line);
                let is_selected = current == Some(item);
                let picked = cluster
                    .as_ref()
                    .filter(|c| is_selected && list.iter().any(|listed| listed.id == c.id));
                let line_menu = match list.as_slice() {
                    [only] => Some(ClusterMenuTarget::for_cluster(only, true)),
                    _ => picked
                        .map(|c| c.id)
                        .or_else(|| default_line_cluster(list, active_cluster.as_ref()))
                        .and_then(|id| list.iter().find(|c| c.id == id))
                        .map(|c| ClusterMenuTarget::for_cluster(c, false)),
                };
                let caption = match (is_selected, &cluster, list.as_slice()) {
                    (true, Some(c), _) | (_, _, [c]) => cluster_caption(c),
                    _ => tf("oneclient.clusters.page.instance_count", &[&list.len()]),
                };
                let on_press = move |_| {
                    selected.set(Some(item));
                    selected_cluster.set(None);
                };
                if grid {
                    VersionCard::new(line, list, caption, is_selected, on_press)
                        .menu(line_menu)
                        .into_element()
                } else {
                    InstanceRow::for_line(line, list, caption, is_selected, on_press)
                        .menu(line_menu)
                        .into_element()
                }
            })
            .collect();

        let instance_rows = |list: &[&Cluster]| -> Vec<Element> {
            list.iter()
                .map(|c| {
                    let item = GridSelection::Instance(c.id);
                    let is_selected = current == Some(item);
                    let on_press = move |_| selected.set(Some(item));
                    let menu = Some(ClusterMenuTarget::for_cluster(c, true));
                    if grid {
                        VersionCard::for_instance(c, is_selected, on_press)
                            .menu(menu)
                            .into_element()
                    } else {
                        InstanceRow::new(c, is_selected, on_press)
                            .menu(menu)
                            .into_element()
                    }
                })
                .collect()
        };

        let sidebar = if let Some(installation) = bedrock_selection {
            BedrockSidebar {
                installation,
                width: sidebar_w,
                on_manage: EventHandler::new(move |_| show_addons.set(true)),
            }
            .into_element()
        } else {
            match (instance, line, cluster) {
                (Some(instance), _, _) => {
                    Sidebar::for_instance(&instance, sidebar_w).into_element()
                }
                (None, Some(line), Some(cluster)) => {
                    let parsed = parse_mc_version(&cluster.mc_version);
                    LineSidebar {
                        major: line.major,
                        key: parsed.and_then(|p| p.key()),
                        loader: cluster.mc_loader,
                        user_created: cluster.user_created,
                        base: Sidebar {
                            picker: line_picker(
                                line,
                                &cluster,
                                &clusters_for_line,
                                selected_cluster,
                            ),
                            description: cluster.description.clone(),
                            ..Sidebar::base(&cluster, sidebar_w)
                        },
                    }
                    .into_element()
                }
                _ => sidebar_error(sidebar_w),
            }
        };

        let mut cards = line_cards;
        cards.extend(instance_rows(&shown_custom));
        cards.extend(instance_rows(&shown_packs));
        cards.extend(bedrock_cards(&shown_bedrock, current, selected, grid));
        let content = instances_body(
            cards,
            columns,
            item_height,
            gap,
            has_sidebar.then_some(sidebar),
            nothing_shown.then(|| {
                if active_filter.shows(Filter::Bedrock)
                    && needle.is_empty()
                    && picked_loaders.is_empty()
                {
                    detection.read().clone()
                } else {
                    t("oneclient.clusters.page.no_matches").to_string()
                }
            }),
        );

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .overflow(Overflow::Clip)
            .padding(PAGE_PADDING)
            .content(Content::Flex)
            .spacing(18.)
            .on_sized(move |event: Event<SizedEventData>| {
                let width = event.data().area.width() - PAGE_PADDING.left() - PAGE_PADDING.right();
                if (width - *body_width.peek()).abs() > 0.5 {
                    *body_width.write() = width;
                }
            })
            .child(page_header(show_create))
            .child(instances_toolbar(
                filter,
                query,
                body_w,
                inline_search.then(|| filters.clone()),
            ))
            .maybe_child((!inline_search).then(|| {
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .content(Content::Flex)
                    .spacing(8.)
                    .child(search_input(query, Size::flex(1.)))
                    .child(filters)
                    .into_element()
            }))
            .child(content)
            .maybe_child(create_modal(show_create))
            .maybe_child((*show_addons.read()).then(|| {
                let window_width = body_w + PAGE_PADDING.left() + PAGE_PADDING.right();
                bedrock_addons_modal(show_addons, (window_width * 0.92).min(850.) - 44.)
            }))
    }
}

fn is_preview(edition: &Installation) -> bool {
    edition.name.contains("Preview")
}

fn visible_editions(
    editions: &[Installation],
    filter: Filter,
    loaders: &[String],
    search: &str,
    sort: Sort,
) -> Vec<Installation> {
    if !filter.shows(Filter::Bedrock) || !loaders.is_empty() {
        return Vec::new();
    }
    let mut shown: Vec<_> = editions
        .iter()
        .filter(|e| edition_matches(e, search))
        .cloned()
        .collect();
    if matches!(sort, Sort::NameAsc | Sort::NameDesc) {
        shown.sort_by_key(|e| e.name.to_lowercase());
        if sort == Sort::NameDesc {
            shown.reverse();
        }
    }
    shown
}

fn visible_selections(
    lines: &[ReleaseLine],
    custom: &[&Cluster],
    packs: &[&Cluster],
    editions: &[Installation],
) -> Vec<GridSelection> {
    lines
        .iter()
        .copied()
        .map(GridSelection::Line)
        .chain(
            custom
                .iter()
                .chain(packs)
                .map(|c| GridSelection::Instance(c.id)),
        )
        .chain(
            editions
                .iter()
                .map(|e| GridSelection::Bedrock(is_preview(e))),
        )
        .collect()
}

fn reconcile_selection(
    current: Option<GridSelection>,
    visible: &[GridSelection],
) -> Option<GridSelection> {
    current
        .filter(|s| visible.contains(s))
        .or_else(|| visible.first().copied())
}

fn bedrock_cards(
    editions: &[Installation],
    current: Option<GridSelection>,
    mut selected: State<Option<GridSelection>>,
    grid: bool,
) -> Vec<Element> {
    editions
        .iter()
        .map(|e| {
            let preview = is_preview(e);
            let item = GridSelection::Bedrock(preview);
            let on_press = move |_| selected.set(Some(item));
            if grid {
                VersionCard::for_bedrock(preview, e.name.clone(), current == Some(item), on_press)
                    .into_element()
            } else {
                InstanceRow::for_bedrock(preview, e.name.clone(), current == Some(item), on_press)
                    .into_element()
            }
        })
        .collect()
}

/// Every edition uses this one grid and the same adjacent details slot.
fn instances_body(
    cards: Vec<Element>,
    columns: usize,
    height: f32,
    gap: f32,
    sidebar: Option<Element>,
    empty: Option<String>,
) -> Element {
    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::flex(1.))
        .content(Content::Flex)
        .spacing(COLUMN_GAP_PX)
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.))
                .height(Size::fill())
                .content(Content::Flex)
                .child(
                    ScrollArea::new()
                        .width(Size::fill())
                        .height(Size::flex(1.))
                        .scrollbar_gutter(true)
                        .spacing(22.)
                        .child(fixed_grid(cards, columns, height, gap))
                        .append_children(empty.map(|text| {
                            label()
                                .text(text)
                                .font_size(text_size(13.))
                                .color(colors::fg_secondary())
                                .into_element()
                        })),
                ),
        )
        .maybe_child(sidebar)
        .into_element()
}

fn bedrock_addons_modal(mut open: State<bool>, content_width: f32) -> Element {
    OverlayPopup::new()
        .on_close(move |()| open.set(false))
        .child(
            rect()
                .width(Size::window_percent(100.))
                .height(Size::window_percent(100.))
                .center()
                .child(
                    rect()
                        .vertical()
                        .width(Size::px(850.))
                        .max_width(Size::window_percent(92.))
                        .height(Size::window_percent(86.))
                        .padding(22.)
                        .spacing(12.)
                        .content(Content::Flex)
                        .corner_radius(rounded(20.))
                        .background(colors::page_elevated())
                        .border(border_all_color(1., colors::component_border()))
                        .child(
                            rect()
                                .horizontal()
                                .width(Size::fill())
                                .content(Content::Flex)
                                .cross_align(Alignment::Center)
                                .child(
                                    label()
                                        .text("Bedrock add-ons")
                                        .font_size(text_size(24.))
                                        .color(colors::fg_strong()),
                                )
                                .child(rect().width(Size::flex(1.)))
                                .child(
                                    Button::new()
                                        .secondary()
                                        .text("Done")
                                        .on_press(move |_| open.set(false)),
                                ),
                        )
                        .child(rect().width(Size::fill()).height(Size::flex(1.)).child(
                            BedrockPanel {
                                embedded: true,
                                search: String::new(),
                                grid: true,
                                width: content_width,
                                addons_only: true,
                            },
                        )),
                ),
        )
        .into_element()
}

fn category_items(mut filter: State<Filter>) -> [TabItem; 5] {
    let active = *filter.read();
    Filter::ALL.map(|value| {
        TabItem::new(value.label(), active == value).on_press(move |_| filter.set(value))
    })
}

fn instances_toolbar(
    filter: State<Filter>,
    query: State<String>,
    width: f32,
    inline_filters: Option<Element>,
) -> Element {
    if width < 420. {
        // Two native tab rows retain readable labels at narrow window widths.
        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::px(80.))
            .border(bottom_border())
            .child(
                TabBar::new()
                    .height(Size::px(40.))
                    .spacing(16.)
                    .font_size(text_size(13.))
                    .tabs(category_items(filter).into_iter().take(3)),
            )
            .child(
                TabBar::new()
                    .height(Size::px(40.))
                    .spacing(16.)
                    .font_size(text_size(13.))
                    .tabs(category_items(filter).into_iter().skip(3)),
            )
            .into_element()
    } else {
        toolbar(category_items(filter), query, inline_filters).into_element()
    }
}

fn create_modal(mut show_create: State<bool>) -> Option<Element> {
    show_create
        .read()
        .then(|| CreateInstanceModal::new(move |()| show_create.set(false)).into_element())
}

pub(crate) fn shown<'a>(
    list: &[&'a Cluster],
    sort: Sort,
    keep: impl Fn(&Cluster) -> bool,
) -> Vec<&'a Cluster> {
    let mut list: Vec<&Cluster> = list.iter().copied().filter(|c| keep(c)).collect();
    match sort {
        Sort::RecentFirst => {}
        Sort::OldestFirst => list.reverse(),
        Sort::NameAsc => list.sort_by_key(|c| c.name.to_lowercase()),
        Sort::NameDesc => list.sort_by_key(|c| std::cmp::Reverse(c.name.to_lowercase())),
    }
    list
}

fn cluster_caption(cluster: &Cluster) -> String {
    format!("{} \u{b7} {}", cluster.mc_version, cluster.mc_loader)
}

fn picker_caption(cluster: &Cluster) -> String {
    if cluster.user_created {
        format!("{} \u{b7} {}", cluster.name, cluster_caption(cluster))
    } else {
        cluster_caption(cluster)
    }
}

fn default_line_cluster(clusters: &[Cluster], active: Option<&Cluster>) -> Option<i64> {
    if let Some(active) = active.filter(|a| clusters.iter().any(|c| c.id == a.id)) {
        return Some(active.id);
    }
    let preferred_key = active
        .and_then(|c| parse_mc_version(&c.mc_version))
        .and_then(|p| p.key());
    resolve_cluster(
        clusters,
        default_version_key(clusters, preferred_key),
        default_loader(clusters, active.map(|c| c.mc_loader)),
    )
    .map(|c| c.id)
}

fn bottom_border() -> Border {
    Border::new()
        .fill(colors::component_border())
        .width(BorderWidth {
            top: 0.,
            right: 0.,
            bottom: 1.,
            left: 0.,
        })
}

pub(crate) fn section_header(title: &str, caption: &str) -> Element {
    rect()
        .horizontal()
        .cross_align(Alignment::Center)
        .spacing(10.)
        .child(
            label()
                .text(title.to_string())
                .font_size(text_size(14.))
                .font_weight(FontWeight::MEDIUM)
                .color(colors::fg_primary()),
        )
        .child(
            label()
                .text(caption.to_string())
                .font_size(text_size(12.))
                .color(colors::fg_secondary()),
        )
        .into_element()
}

pub(crate) fn toolbar(
    tabs: impl IntoIterator<Item = TabItem>,
    query: State<String>,
    inline_filters: Option<Element>,
) -> impl IntoElement {
    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(TOOLBAR_HEIGHT_PX))
        .cross_align(Alignment::Center)
        .content(Content::Flex)
        .border(bottom_border())
        .child(
            TabBar::new()
                .width(Size::auto())
                .height(Size::fill())
                .spacing(16.)
                .font_size(text_size(13.))
                .tabs(tabs),
        )
        .child(rect().width(Size::flex(1.0)))
        .maybe_child(inline_filters.map(|filters| {
            rect()
                .horizontal()
                .spacing(8.)
                .child(search_input(query, Size::px(SEARCH_WIDTH_PX)))
                .child(filters)
                .into_element()
        }))
}

pub(crate) fn filter_menu(
    available: &[String],
    mut loaders: State<Vec<String>>,
    mut sort: State<Sort>,
) -> Element {
    let picked = loaders.read().clone();
    let sort_by = *sort.read();

    FilterMenu::new(!picked.is_empty() || sort_by != Sort::RecentFirst)
        .section(
            t("oneclient.clusters.page.sort_by"),
            Sort::ALL.map(|option| {
                FilterOption::new(option.label(), sort_by == option, move |()| {
                    sort.set(option)
                })
            }),
        )
        .section(
            t("oneclient.clusters.page.loader"),
            available.iter().map(|loader| {
                let name = loader.clone();
                FilterOption::new(loader.clone(), picked.contains(loader), move |()| {
                    let mut next = loaders.peek().clone();
                    if next.contains(&name) {
                        next.retain(|l| *l != name);
                    } else {
                        next.push(name.clone());
                    }
                    loaders.set(next);
                })
            }),
        )
        .into_element()
}

fn layout_toggle(layout: State<ViewLayout>) -> Element {
    SegmentedControl::new(layout)
        .height(34.)
        .icon_size(15.)
        .equal_width(34.)
        .segment(Segment::new(ViewLayout::List).icon(IconType::ParagraphWrap))
        .segment(Segment::new(ViewLayout::Grid).icon(IconType::DotsGrid))
        .into_element()
}

pub(crate) fn search_input(query: State<String>, width: Size) -> Element {
    TextInput::new(query)
        .width(width)
        .height(Size::px(34.))
        .placeholder(t("oneclient.clusters.page.search"))
        .leading(
            Icon::new(IconType::SearchMd)
                .size(14.)
                .color(colors::fg_secondary())
                .into_element(),
        )
        .into_element()
}

fn line_picker(
    line: ReleaseLine,
    cluster: &Cluster,
    siblings: &[Cluster],
    mut selected_cluster: State<Option<i64>>,
) -> Option<Element> {
    if siblings.len() <= 1 {
        return None;
    }

    let options: Vec<String> = siblings.iter().map(picker_caption).collect();
    let current = siblings
        .iter()
        .position(|c| c.id == cluster.id)
        .unwrap_or(0);
    let ids: Vec<i64> = siblings.iter().map(|c| c.id).collect();

    Some(
        rect()
            .vertical()
            .width(Size::fill())
            .spacing(8.)
            .child(
                label()
                    .text(tf(
                        "oneclient.clusters.page.instances_on",
                        &[&siblings.len(), &line_title(line, siblings)],
                    ))
                    .font_size(text_size(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .color(colors::fg_secondary()),
            )
            .child(
                Dropdown::new(options[current].clone(), options)
                    .outlined()
                    .width(Size::fill())
                    .height(Size::px(40.))
                    .on_select(move |idx: usize| {
                        if let Some(id) = ids.get(idx).copied() {
                            selected_cluster.set(Some(id));
                        }
                    }),
            )
            .into_element(),
    )
}

#[derive(Clone, PartialEq)]
struct Sidebar {
    width: f32,
    cluster_id: i64,
    uses_bundles: bool,
    art: DynamicArt,
    type_label: &'static str,
    title: String,
    subtitle: String,
    description: Option<String>,
    meta: Vec<(&'static str, String)>,
    folder: Option<PathBuf>,
    picker: Option<Element>,
}

impl Sidebar {
    fn base(cluster: &Cluster, width: f32) -> Self {
        Self {
            width,
            cluster_id: cluster.id,
            uses_bundles: cluster.uses_bundles(),
            art: DynamicArt::for_cluster(cluster).max_edge(ART_PREVIEW_EDGE),
            type_label: "OneClient",
            title: cluster.name.clone(),
            subtitle: cluster_caption(cluster),
            description: None,
            meta: vec![
                ("Minecraft", cluster.mc_version.clone()),
                (
                    t("oneclient.clusters.page.loader"),
                    cluster.mc_loader.to_string(),
                ),
                (
                    t("oneclient.clusters.page.meta.last_played"),
                    last_played_label(cluster.last_played),
                ),
            ],
            folder: cluster.dir().ok(),
            picker: None,
        }
    }

    fn for_instance(cluster: &Cluster, width: f32) -> Self {
        let mut sidebar = Self::base(cluster, width);
        sidebar.type_label = if cluster.linked_modpack_hash.is_some() {
            t("oneclient.clusters.page.type.modpack")
        } else {
            t("oneclient.clusters.page.type.custom")
        };
        sidebar.description = cluster.description.clone();
        sidebar.meta.push((
            t("oneclient.clusters.page.meta.playtime"),
            format_duration(i64::try_from(cluster.overall_played.as_secs()).unwrap_or(i64::MAX)),
        ));
        sidebar
    }
}

#[derive(PartialEq)]
struct LineSidebar {
    major: u32,
    key: Option<VersionKey>,
    loader: GameLoader,
    user_created: bool,
    base: Sidebar,
}

impl Component for LineSidebar {
    fn render(&self) -> impl IntoElement {
        let metadata = use_version_metadata(Some(self.major), self.key, Some(self.loader));

        let mut sidebar = self.base.clone();
        if let Some(metadata) = metadata {
            if !self.user_created {
                sidebar.title = metadata.name;
            }
            sidebar.description = sidebar.description.or(metadata.long_description);
        }
        sidebar
    }
}

impl Component for Sidebar {
    fn render(&self) -> impl IntoElement {
        let mut sidebar_height = use_state(|| 0f32);
        let mut active_id = use_active_cluster_id();
        let dispatch = use_dispatch();
        let game = use_game_snapshot();
        let launcher = use_launcher();

        let cluster_id = self.cluster_id;
        let syncing = launch_syncing(&launcher, self.uses_bundles);
        let shared_dir_taken = use_shared_dir_taken(cluster_id);
        let art_height = art_height_for(*sidebar_height.read());
        let top_padding = if art_height.is_some() { 4. } else { 22. };

        sidebar_frame(self.width)
            .on_sized(move |event: Event<SizedEventData>| {
                let height = event.data().area.height();
                if (*sidebar_height.peek() - height).abs() > 0.5 {
                    *sidebar_height.write() = height;
                }
            })
            .maybe_child(
                art_height.map(|height| sidebar_art(self.art.clone(), self.type_label, height)),
            )
            .child(
                rect()
                    .vertical()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .content(Content::Flex)
                    .padding(Gaps::new(top_padding, 22., 22., 22.))
                    .spacing(18.)
                    .child(
                        ScrollArea::new()
                            .width(Size::fill())
                            .height(Size::flex(1.0))
                            .scrollbar_gutter(true)
                            .spacing(18.)
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::fill())
                                    .spacing(4.)
                                    .child(
                                        label()
                                            .text(self.title.clone())
                                            .font_size(text_size(24.))
                                            .font_weight(FontWeight::SEMI_BOLD)
                                            .color(colors::fg_strong()),
                                    )
                                    .child(
                                        label()
                                            .text(self.subtitle.clone())
                                            .font_size(text_size(13.))
                                            .color(colors::fg_secondary()),
                                    ),
                            )
                            .append_children(self.picker.clone())
                            .child(meta_list(&self.meta))
                            .append_children(self.description.clone().map(|text| {
                                label()
                                    .text(text)
                                    .font_size(text_size(12.))
                                    .color(colors::fg_secondary())
                                    .into_element()
                            })),
                    )
                    .child(
                        rect()
                            .horizontal()
                            .width(Size::fill())
                            .content(Content::Flex)
                            .spacing(8.)
                            .child(play_button(
                                cluster_id,
                                dispatch,
                                launch_button_state(&game, cluster_id, syncing, shared_dir_taken),
                            ))
                            .child(
                                Button::new()
                                    .secondary()
                                    .icon()
                                    .tooltip(t("oneclient.clusters.page.instance_settings"))
                                    .on_press(move |_| {
                                        *active_id.write() = Some(cluster_id);
                                        let _ = RouterContext::get()
                                            .push(Route::ClusterSettings { cluster_id });
                                    })
                                    .child(Icon::new(IconType::Settings01).size(16.)),
                            )
                            .maybe_child(self.folder.clone().map(open_folder_button)),
                    ),
            )
    }
}

fn sidebar_frame(width: f32) -> Rect {
    rect()
        .width(Size::px(width))
        .min_width(Size::px(width))
        .height(Size::fill())
        .vertical()
        .content(Content::Flex)
        .corner_radius(rounded(20.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .overflow(Overflow::Clip)
}

#[derive(PartialEq)]
struct BedrockSidebar {
    installation: Installation,
    width: f32,
    on_manage: EventHandler<()>,
}

impl Component for BedrockSidebar {
    fn render(&self) -> impl IntoElement {
        let mut height = use_state(|| 0f32);
        let mut status = use_state(String::new);
        let installation = self.installation.clone();
        let on_manage = self.on_manage.clone();
        let art_height = art_height_for(*height.read());
        sidebar_frame(self.width)
            .on_sized(move |event: Event<SizedEventData>| {
                let next = event.data().area.height();
                if (*height.peek() - next).abs() > 0.5 { height.set(next); }
            })
            .maybe_child(art_height.map(|height| sidebar_image(DynamicArt::bundled_image(), "Bedrock", height)))
            .child(rect().vertical().width(Size::fill()).height(Size::flex(1.)).content(Content::Flex)
                .padding(Gaps::new(if art_height.is_some() { 4. } else { 22. }, 22., 22., 22.)).spacing(18.)
                .child(ScrollArea::new().width(Size::fill()).height(Size::flex(1.)).scrollbar_gutter(true).spacing(18.)
                    .child(rect().vertical().width(Size::fill()).spacing(4.)
                        .child(label().text(self.installation.name.clone()).font_size(text_size(24.)).font_weight(FontWeight::SEMI_BOLD).color(colors::fg_strong()))
                        .child(label().text(if is_preview(&self.installation) { "Preview · Windows" } else { "Bedrock · Windows" }).font_size(text_size(13.)).color(colors::fg_secondary())))
                    .child(meta_list(&[("Edition", if is_preview(&self.installation) { "Preview".into() } else { "Bedrock".into() }), ("Platform", "Windows".into()), ("Status", "Installed".into())]))
                    .child(label().text("Launch your installed Windows edition. Manage add-ons here, then enable them in your Minecraft world settings.").font_size(text_size(12.)).color(colors::fg_secondary()))
                    .child(Button::new().secondary().text("Manage add-ons").on_press(move |_| on_manage.call(())))
                    .append_children((!status.read().is_empty()).then(|| label().text(status.read().clone()).font_size(text_size(12.)).color(colors::fg_secondary()).into_element())))
                .child(Button::new().primary().width(Size::fill()).text("Play").on_press(move |_| {
                    match bedrock::launch(&installation) {
                        Ok(()) => status.set("Launch requested through Windows.".into()),
                        Err(error) => status.set(format!("Could not launch Minecraft: {error}")),
                    }
                })))
    }
}

fn sidebar_art(art: DynamicArt, type_label: &str, height: f32) -> Element {
    sidebar_image(art.into_element(), type_label, height)
}

fn sidebar_image(art: Element, type_label: &str, height: f32) -> Element {
    rect()
        .width(Size::fill())
        .height(Size::px(height))
        .child(
            rect()
                .width(Size::fill())
                .height(Size::fill())
                .position(Position::new_absolute())
                .child(art),
        )
        .child(
            rect()
                .width(Size::fill())
                .height(Size::fill())
                .position(Position::new_absolute())
                .layer(Layer::Relative(3))
                .background(
                    LinearGradient::new()
                        .angle(0.)
                        .stop((colors::page_elevated().with_a(0), 40.))
                        .stop((colors::page_elevated().with_a(242), 100.)),
                ),
        )
        .child(
            rect()
                .position(Position::new_absolute().top(14.).left(14.))
                .layer(Layer::Relative(4))
                .padding(Gaps::new_symmetric(5., 10.))
                .corner_radius(rounded(8.))
                .background(Color::from_af32rgb(0.66, 11, 16, 19))
                .child(
                    label()
                        .text(type_label.to_string())
                        .font_size(text_size(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .color(colors::on_media()),
                ),
        )
        .into_element()
}

fn meta_list(meta: &[(&'static str, String)]) -> Element {
    rect()
        .vertical()
        .width(Size::fill())
        .children(meta.iter().map(|(key, value)| {
            rect()
                .horizontal()
                .width(Size::fill())
                .main_align(Alignment::SpaceBetween)
                .padding(Gaps::new_symmetric(9., 0.))
                .border(bottom_border())
                .child(
                    label()
                        .text(key.to_string())
                        .font_size(text_size(13.))
                        .color(colors::fg_secondary()),
                )
                .child(
                    label()
                        .text(value.clone())
                        .font_size(text_size(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .color(colors::fg_primary()),
                )
                .into_element()
        }))
        .into_element()
}

fn art_height_for(sidebar_height: f32) -> Option<f32> {
    if sidebar_height <= 0. {
        return Some(ART_MAX_HEIGHT_PX);
    }
    if sidebar_height < ART_MIN_SIDEBAR_PX {
        return None;
    }
    Some((sidebar_height * 0.32).min(ART_MAX_HEIGHT_PX))
}

fn play_button(
    cluster_id: i64,
    dispatch: crate::Actions,
    state: (&'static str, bool),
) -> impl IntoElement {
    let (label, enabled) = state;
    Button::new()
        .primary()
        .width(Size::flex(1.))
        .enabled(enabled)
        .on_press(move |_| {
            if enabled {
                dispatch.launch_cluster(cluster_id);
            }
        })
        .text(label)
}

fn page_header(mut show_create: State<bool>) -> impl IntoElement {
    rect()
        .horizontal()
        .width(Size::fill())
        .cross_align(Alignment::End)
        .content(Content::Flex)
        .spacing(16.)
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.))
                .spacing(6.)
                .child(
                    label()
                        .text(t("oneclient.clusters.page.title"))
                        .font_size(text_size(32.))
                        .font_weight(FontWeight::SEMI_BOLD)
                        .color(colors::fg_strong()),
                )
                .child(
                    label()
                        .text(t("oneclient.clusters.page.description"))
                        .font_size(text_size(13.))
                        .color(colors::fg_secondary()),
                ),
        )
        .child(
            Button::new()
                .primary()
                .on_press(move |_| show_create.set(true))
                .child(Icon::new(IconType::Plus).size(16.))
                .text(t("oneclient.clusters.page.new_instance")),
        )
}

fn sidebar_error(width: f32) -> Element {
    rect()
        .width(Size::px(width))
        .height(Size::fill())
        .vertical()
        .padding(16.)
        .spacing(8.)
        .corner_radius(rounded(20.))
        .border(border_all_color(1., colors::component_border()))
        .background(colors::component_bg())
        .child(
            label()
                .text(t("oneclient.clusters.page.error.title"))
                .font_size(text_size(14.))
                .color(colors::fg_secondary()),
        )
        .child(
            label()
                .text(t("oneclient.clusters.page.error.hint"))
                .font_size(text_size(14.))
                .color(colors::fg_secondary()),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use freya_testing::prelude::*;
    use std::time::Duration;

    #[test]
    fn five_instance_categories_fit_and_switch_without_java_instances() {
        for width in [320., 480., 640., 1000.] {
            let app = move || {
                let filter = consume_context::<State<Filter>>();
                let query = use_state(String::new);
                rect()
                    .vertical()
                    .width(Size::fill())
                    .padding(PAGE_PADDING)
                    .child(instances_toolbar(filter, query, width - 56., None))
            };
            let (mut runner, filter) = TestingRunner::new(
                app,
                (width, 180.).into(),
                |runner| runner.provide_root_context(|| State::create(Filter::All)),
                1.,
            );
            runner.poll_n(Duration::ZERO, 3);
            for expected in Filter::ALL {
                let text = expected.label();
                let bounds = runner
                    .find(|node, element| {
                        Label::try_downcast(element)
                            .filter(|label| label.text.as_ref() == text)
                            .map(|_| node.layout().area)
                    })
                    .expect("Instances category remains available without Java clusters");
                assert!(
                    bounds.origin.x >= 28. && bounds.origin.x + bounds.size.width <= width - 28.,
                    "Clipped category {text}: {bounds:?}"
                );
                assert!(
                    bounds.size.height <= 30.,
                    "Wrapped category {text}: {bounds:?}"
                );
                runner.click_cursor((
                    f64::from(bounds.origin.x + bounds.size.width / 2.),
                    f64::from(bounds.origin.y + bounds.size.height / 2.),
                ));
                runner.poll_n(Duration::ZERO, 3);
                runner.run_in(|| assert!(*filter.peek() == expected));
            }
        }
    }
    fn fixture_editions() -> Vec<Installation> {
        vec![
            Installation {
                name: "Minecraft for Windows".into(),
                aumid: "release-fixture".into(),
            },
            Installation {
                name: "Minecraft Preview".into(),
                aumid: "preview-fixture".into(),
            },
        ]
    }

    #[test]
    fn all_includes_bedrock_without_java_and_reconciles_selection_across_filters() {
        let editions = fixture_editions();
        for filter in [Filter::All, Filter::Bedrock] {
            let shown = visible_editions(&editions, filter, &[], "", Sort::RecentFirst);
            let visible = visible_selections(&[], &[], &[], &shown);
            assert_eq!(
                visible,
                vec![GridSelection::Bedrock(false), GridSelection::Bedrock(true)]
            );
            assert_eq!(
                reconcile_selection(None, &visible),
                Some(GridSelection::Bedrock(false))
            );
            assert_eq!(
                reconcile_selection(Some(GridSelection::Bedrock(true)), &visible),
                Some(GridSelection::Bedrock(true))
            );
        }
        let java = ReleaseLine {
            major: 26,
            minor: Some(3),
        };
        let all = visible_selections(&[java], &[], &[], &editions);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0], GridSelection::Line(java));
        assert_eq!(
            reconcile_selection(Some(GridSelection::Line(java)), &all),
            Some(GridSelection::Line(java))
        );
        let bedrock = visible_selections(&[], &[], &[], &editions);
        assert_eq!(
            reconcile_selection(Some(GridSelection::Line(java)), &bedrock),
            Some(GridSelection::Bedrock(false))
        );
        let only_java = visible_selections(&[java], &[], &[], &[]);
        assert_eq!(
            reconcile_selection(Some(GridSelection::Bedrock(false)), &only_java),
            Some(GridSelection::Line(java))
        );
        assert_eq!(
            reconcile_selection(Some(GridSelection::Bedrock(false)), &[]),
            None
        );
    }

    #[test]
    fn bedrock_uses_shared_search_loader_filter_and_sort() {
        let editions = fixture_editions();
        assert_eq!(
            visible_editions(&editions, Filter::All, &[], "preview", Sort::RecentFirst).len(),
            1
        );
        assert_eq!(
            visible_editions(&editions, Filter::All, &[], "bedrock", Sort::RecentFirst).len(),
            2
        );
        assert!(
            visible_editions(&editions, Filter::All, &[], "missing", Sort::RecentFirst).is_empty()
        );
        assert!(
            visible_editions(
                &editions,
                Filter::All,
                &["Fabric".into()],
                "",
                Sort::RecentFirst
            )
            .is_empty()
        );
        for filter in [Filter::OneClient, Filter::Custom, Filter::Modpacks] {
            assert!(visible_editions(&editions, filter, &[], "", Sort::RecentFirst).is_empty());
        }
        assert!(is_preview(
            &visible_editions(&editions, Filter::All, &[], "", Sort::NameDesc)[0]
        ));
        assert!(!is_preview(
            &visible_editions(&editions, Filter::All, &[], "", Sort::NameAsc)[0]
        ));
    }

    #[test]
    fn shared_all_grid_selects_bedrock_and_opens_management_without_launching() {
        for (width, grid) in [(850., true), (1200., true), (850., false), (1200., false)] {
            let app = move || {
                let mut selected = consume_context::<State<Option<GridSelection>>>();
                let mut managed = consume_context::<State<bool>>();
                let filter = use_state(|| Filter::All);
                let query = use_state(String::new);
                let editions = visible_editions(
                    &fixture_editions(),
                    *filter.read(),
                    &[],
                    &query.read(),
                    Sort::RecentFirst,
                );
                let visible = visible_selections(&[], &[], &[], &editions);
                let current = reconcile_selection(*selected.read(), &visible);
                if *selected.read() != current {
                    selected.set(current);
                }
                let sidebar = current
                    .and_then(|s| {
                        editions
                            .iter()
                            .find(|e| s == GridSelection::Bedrock(is_preview(e)))
                    })
                    .map(|e| {
                        BedrockSidebar {
                            installation: e.clone(),
                            width: 300.,
                            on_manage: EventHandler::new(move |_| managed.set(true)),
                        }
                        .into_element()
                    });
                rect()
                    .vertical()
                    .width(Size::fill())
                    .height(Size::fill())
                    .content(Content::Flex)
                    .padding(28.)
                    .spacing(18.)
                    .child(instances_toolbar(filter, query, width - 56., None))
                    .child(instances_body(
                        bedrock_cards(&editions, current, selected, grid),
                        grid_columns_for_width(width - 380., if grid { 300. } else { 480. }, 10.),
                        if grid { 150. } else { 56. },
                        10.,
                        sidebar,
                        None,
                    ))
            };
            let (mut runner, (selected, managed)) = TestingRunner::new(
                app,
                (width, 700.).into(),
                |runner| {
                    (
                        runner.provide_root_context(|| State::create(None::<GridSelection>)),
                        runner.provide_root_context(|| State::create(false)),
                    )
                },
                1.,
            );
            runner.poll_n(Duration::from_millis(25), 20);
            let preview = runner
                .find(|node, element| {
                    Label::try_downcast(element)
                        .filter(|l| l.text.as_ref() == "Minecraft Preview")
                        .map(|_| node.layout().area)
                })
                .expect("Bedrock visible directly in All");
            assert!(preview.min_x() >= 28. && preview.max_x() < width - 300.);
            runner.click_cursor((preview.center().x.into(), preview.center().y.into()));
            runner.poll_n(Duration::ZERO, 4);
            runner.run_in(|| assert_eq!(*selected.peek(), Some(GridSelection::Bedrock(true))));
            let manage = runner
                .find(|node, element| {
                    Label::try_downcast(element)
                        .filter(|l| l.text.as_ref() == "Manage add-ons")
                        .map(|_| node.layout().area)
                })
                .expect("Shared details action");
            assert!(manage.min_x() > width - 340. && manage.max_x() < width);
            runner.click_cursor((manage.center().x.into(), manage.center().y.into()));
            runner.poll_n(Duration::ZERO, 4);
            runner.run_in(|| assert!(*managed.peek()));
            if let Some(folder) = std::env::var_os("ONECLIENT_BEDROCK_SNAPSHOTS") {
                let folder = std::path::PathBuf::from(folder);
                std::fs::create_dir_all(&folder).unwrap();
                runner.render_to_file(folder.join(format!("shared-all-{width:.0}-{grid}.png")));
            }
        }
    }
}
