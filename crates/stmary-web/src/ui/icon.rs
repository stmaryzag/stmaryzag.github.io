//! Icon — inline SVG icon set (~42 nav/system/media icons, currentColor,
//! lucide style: 24×24 stroke 2, round caps). B1 shipped the nav subset;
//! B2 completes the kit set (plan §8.2 "Icon (~40 inline SVGs)").

use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconName {
    Home,
    Bell,
    User,
    Users,
    BookOpen,
    Clipboard,
    CalendarCheck,
    Trophy,
    Shield,
    Settings,
    Layers,
    Sparkles,
    Crown,
    Chart,
    Phone,
    LogOut,
    Search,
    X,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    Menu,
    Check,
    Info,
    Star,
    Award,
    Medal,
    Flame,
    TrendingUp,
    TrendingDown,
    AlertTriangle,
    RefreshCw,
    Calendar,
    Clock,
    Play,
    Pause,
    Volume2,
    VolumeX,
    Upload,
    Image,
    Music,
    MoreVertical,
    Camera,
    Download,
    MapPin,
    Cake,
    Eye,
    EyeOff,
    Copy,
    Send,
    CreditCard,
    UserCheck,
    Activity,
    Plus,
    RotateCcw,
    AlertCircle,
    Zap,
    Pencil,
    Trash2,
    FileQuestion,
    ExternalLink,
}

/// Hand-authored path data (multiple subpaths share one `d`).
const fn path(name: IconName) -> &'static str {
    match name {
        IconName::Home => "M3 10.5 12 3l9 7.5V21h-6v-6H9v6H3z",
        IconName::Bell => {
            "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.9 1.9 0 0 0 3.4 0"
        }
        IconName::User => "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0",
        IconName::Users => "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M10 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8M22 21v-2a4 4 0 0 0-3-3.9M16 3.1a4 4 0 0 1 0 7.8",
        IconName::BookOpen => "M12 6v15M6 21V8a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v13M4 21h16",
        IconName::Clipboard => "M9 2h6v3H9zM7 5H4v17h16V5h-3M9 12h6M9 16h4",
        IconName::CalendarCheck => "M5 5h14v16H5zM16 3v4M8 3v4M3 9h18M9 14l2 2 4-4",
        IconName::Trophy => "M6 3h12v6a6 6 0 0 1-12 0zM6 5H3v2a4 4 0 0 0 4 4M18 5h3v2a4 4 0 0 1-4 4M12 15v4M8 21h8",
        IconName::Shield => "M12 2l8 4v6c0 5-3.5 8-8 10-4.5-2-8-5-8-10V6z",
        IconName::Settings => "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M19.1 4.9 17 7M7 17l-2.1 2.1",
        IconName::Layers => "M12 2 2 7l10 5 10-5zM2 12l10 5 10-5M2 17l10 5 10-5",
        IconName::Sparkles => "M12 3l1.8 4.6L18 9l-4.2 1.4L12 15l-1.8-4.6L6 9l4.2-1.4zM19 15l.9 2.1 2.1.9-2.1.9L19 21l-.9-2.1-2.1-.9 2.1-.9z",
        IconName::Crown => "M3 7l4 4 5-7 5 7 4-4v12H3zM5 21h14",
        IconName::Chart => "M3 3v18h18M8 17V9M13 17V5M18 17v-7",
        IconName::Phone => "M22 16.9v3a2 2 0 0 1-2.2 2 19.8 19.8 0 0 1-8.6-3 19.5 19.5 0 0 1-6-6A19.8 19.8 0 0 1 2 4.2 2 2 0 0 1 4 2h3a2 2 0 0 1 2 1.7c.1.9.3 1.8.6 2.6a2 2 0 0 1-.5 2.1L8 9.5a16 16 0 0 0 6.5 6.5l1.1-1.1a2 2 0 0 1 2.1-.5c.8.3 1.7.5 2.6.6A2 2 0 0 1 22 16.9z",
        IconName::LogOut => "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9",
        IconName::Search => "M11 3a8 8 0 1 0 0 16 8 8 0 0 0 0-16M21 21l-4.3-4.3",
        IconName::X => "M18 6 6 18M6 6l12 12",
        IconName::ChevronDown => "m6 9 6 6 6-6",
        IconName::ChevronLeft => "m15 18-6-6 6-6",
        IconName::ChevronRight => "m9 18 6-6-6-6",
        IconName::Menu => "M4 6h16M4 12h16M4 18h16",
        IconName::Check => "M20 6 9 17l-5-5",
        IconName::Info => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 8v.01M12 11v5",
        IconName::Star => "M12 2l3 6.6 7 .6-5.2 4.6 1.5 6.8L12 17.3 5.7 20.6l1.5-6.8L2 9.2l7-.6z",
        IconName::Award => "M12 15a6 6 0 1 0 0-12 6 6 0 0 0 0 12M8.2 13.9 7 22l5-3 5 3-1.2-8.1",
        IconName::Medal => "M8 3h8l-4 8zM12 21a6 6 0 1 1 0-12 6 6 0 0 1 0 12",
        IconName::Flame => "M12 2s5 5 5 10a5 5 0 0 1-10 0c0-2 1-3.5 2-5 .5 2 1 3 2 3 0-3-1-5-1-8M12 22a5 5 0 0 0 5-5",
        IconName::TrendingUp => "M22 7l-8.5 8.5-5-5L2 17M16 7h6v6",
        IconName::TrendingDown => "M22 17l-8.5-8.5-5 5L2 7M16 17h6v-6",
        IconName::AlertTriangle => "M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0M12 9v4M12 17h.01",
        IconName::RefreshCw => "M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5",
        IconName::Calendar => "M5 4h14v17H5zM16 3v4M8 3v4M3 9h18M9 14h6M9 17h4",
        IconName::Clock => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 7v5l3 3",
        IconName::Play => "M6 4 20 12 6 20z",
        IconName::Pause => "M8 4v16M16 4v16",
        IconName::Volume2 => "M11 5 6 9H2v6h4l5 4zM19.1 4.9a10 10 0 0 1 0 14.2M15.5 8.5a5 5 0 0 1 0 7",
        IconName::VolumeX => "M11 5 6 9H2v6h4l5 4zM22 9l-6 6M16 9l6 6",
        IconName::Upload => "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12",
        IconName::Image => "M3 5h18v14H3zM8.5 11a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3M21 15l-5-5L5 19",
        IconName::Music => "M9 18V5l12-2v13M9 9l12-2M6 21a3 3 0 1 1 0-6 3 3 0 0 1 0 6M18 19a3 3 0 1 1 0-6 3 3 0 0 1 0 6",
        IconName::MoreVertical => "M12 5v.01M12 12v.01M12 19v.01",
        IconName::Camera => "M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3zM12 16a3 3 0 1 0 0-6 3 3 0 0 0 0 6",
        IconName::Download => "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3",
        IconName::MapPin => "M20 10c0 6-8 12-8 12s-8-6-8-12a8 8 0 0 1 16 0M12 12a2 2 0 1 0 0-4 2 2 0 0 0 0 4",
        IconName::Cake => "M4 21h16M5 21v-7a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v7M12 3v5M10 3h4M8 14c1.5 1.5 3.5 1.5 4 0 .5 1.5 2.5 1.5 4 0",
        IconName::Eye => "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6",
        IconName::EyeOff => "M3 3l18 18M10.6 10.6a3 3 0 0 0 4.2 4.2M9.4 4.6A9.9 9.9 0 0 1 12 5c6.5 0 10 7 10 7a18.4 18.4 0 0 1-2.7 3.7M6.2 6.7A18.3 18.3 0 0 0 2 12s3.5 7 10 7c1 0 1.9-.2 2.8-.5",
        IconName::Copy => "M9 9h11v11H9zM5 15H4V4h11v1",
        IconName::Send => "M22 2 11 13M22 2l-7 20-4-9-9-4z",
        IconName::CreditCard => "M3 5h18v14H3zM3 10h18M7 15h4",
        IconName::UserCheck => "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 3a4 4 0 1 0 0 8 4 4 0 0 0 0-8M16 11l2 2 4-4",
        IconName::Activity => "M22 12h-4l-3 9L9 3l-3 9H2",
        IconName::Plus => "M12 5v14M5 12h14",
        IconName::RotateCcw => "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5",
        IconName::AlertCircle => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 8v4M12 16h.01",
        IconName::Zap => "M13 2 3 14h7l-1 8 10-12h-7l1-8",
        IconName::Pencil => "M17 3a2.828 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z",
        IconName::Trash2 => {
            "M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M10 11v6M14 11v6"
        }
        IconName::FileQuestion => "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h9M14 2v4a2 2 0 0 0 2 2h4M10 12a2 2 0 1 1 4 0c0 1-2 1.5-2 3M10.5 17.5h.01",
        IconName::ExternalLink => "M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6M15 3h6v6M10 14 21 3",
    }
}

#[component]
pub fn Icon(name: IconName, #[prop(default = 20u32)] size: u32) -> impl IntoView {
    let d = path(name);
    view! {
        <svg
            class="icon"
            width=size
            height=size
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
        >
            <path d=d/>
        </svg>
    }
}
