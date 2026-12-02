//! Coarse fallback lexicon.

pub(crate) const COARSE_NEGATIVE: &[&str] = &[
    "bug",
    "slow",
    "error",
    "fail",
    "broken",
    "crash",
    "bad",
    "terrible",
    "awful",
    "hate",
    "problem",
    "issue",
    "can't",
    "cannot",
    "doesn't work",
    "does not work",
    "failed",
    "frustrated",
    "unresponsive",
    "missing",
    "incomplete",
    "spam",
    "never",
    "wrong",
    "unusable",
    "unable",
    "useless",
    "missed",
    "blocked",
    "lost",
    "stuck",
];

pub(crate) const COARSE_POSITIVE: &[&str] =
    &["love", "great", "excellent", "awesome", "amazing", "nice"];

pub(crate) const COARSE_CATEGORIES: &[(&str, &[&str])] = &[
    (
        "login/auth",
        &[
            "login",
            "signin",
            "password",
            "authentication",
            "verify",
            "otp",
            "2fa",
            "sso",
        ],
    ),
    (
        "billing/payments",
        &[
            "billing",
            "invoice",
            "payment",
            "checkout",
            "card",
            "charge",
            "refund",
            "subscription",
        ],
    ),
    (
        "onboarding",
        &[
            "onboarding",
            "signup",
            "register",
            "setup",
            "welcome",
            "first time",
        ],
    ),
    (
        "performance",
        &[
            "slow",
            "lag",
            "delay",
            "loading",
            "takes too long",
            "freeze",
            "hang",
        ],
    ),
    (
        "stability/crash",
        &[
            "error",
            "crash",
            "broken",
            "fail",
            "unresponsive",
            "exception",
            "segfault",
            "stack",
        ],
    ),
    (
        "ui/ux",
        &[
            "layout",
            "button",
            "ui",
            "design",
            "usability",
            "click",
            "menu",
            "styling",
        ],
    ),
    (
        "feature request",
        &[
            "feature",
            "wish",
            "would like",
            "add",
            "request",
            "enhancement",
        ],
    ),
    (
        "data/export",
        &[
            "export",
            "csv",
            "excel",
            "download",
            "import",
            "spreadsheet",
            "column",
        ],
    ),
    (
        "api/integration",
        &["api", "endpoint", "integration", "webhook", "sdk"],
    ),
    (
        "notifications",
        &[
            "notification",
            "notifications",
            "email",
            "alert",
            "push",
            "spam",
            "inbox",
        ],
    ),
    (
        "security/privacy",
        &[
            "security",
            "privacy",
            "hack",
            "unauthorized",
            "suspicious",
            "leak",
            "pii",
        ],
    ),
];

pub(crate) const COARSE_INTENTS: &[(&str, &[&str])] = &[
    (
        "bug",
        &[
            "error",
            "crash",
            "broken",
            "doesn't work",
            "fail",
            "bug",
            "missing",
            "incomplete",
        ],
    ),
    (
        "performance",
        &["slow", "delay", "loading", "takes too long"],
    ),
    (
        "feature_request",
        &["feature", "should", "wish", "would like", "add", "request"],
    ),
    ("praise", &["love", "great", "excellent", "awesome"]),
];

// ---------------------------------------------------------------------------
// Detailed lexicon (mirrors IntelligentEnrichmentStage._deterministic)
// ---------------------------------------------------------------------------
