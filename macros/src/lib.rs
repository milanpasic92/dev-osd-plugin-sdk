// SPDX-License-Identifier: MIT

//! Proc-macro for the DevOsd plugin SDK (plugin model v2).
//!
//! Provides `#[devosd::plugin(...)]`: attaches plugin metadata, settings schema, section and
//! capabilities to a `fn fetch(ctx: &Context)` returning `Result<View>`, `Result<PluginOutput>`
//! (with optional sections / `settingsSchema`) or another `Into<PluginOutput>` type,
//! generates the Manifest v2 JSON from those attributes (single source of truth), embeds it in
//! the compiled WASM module as marker-delimited data, and exports the WASM v2 symbols
//! `devosd_alloc`, `devosd_free` and `devosd_fetch`.

use proc_macro::TokenStream;
use proc_macro2::{Literal, Span, TokenStream as TokenStream2};
use quote::quote;
use dev_osd_plugin_sdk_manifest::{
    validate_settings_entry, SettingField, SettingOption, SettingType,
};
use serde_json::Value;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{
    bracketed, parenthesized, parse_macro_input, Ident, ItemFn, Lit, LitBool, LitInt, LitStr,
    Token,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    String,
    Secret,
    Bool,
    Number,
    Select,
    Multiselect,
    List,
}

impl Kind {
    fn parse(name: &str, span: Span) -> syn::Result<Self> {
        match name {
            "string" => Ok(Kind::String),
            "secret" => Ok(Kind::Secret),
            "bool" => Ok(Kind::Bool),
            "number" => Ok(Kind::Number),
            "select" => Ok(Kind::Select),
            "multiselect" => Ok(Kind::Multiselect),
            "list" => Ok(Kind::List),
            other => Err(syn::Error::new(
                span,
                format!(
                    "unknown setting type '{other}' (expected string, secret, bool, number, select, multiselect or list)"
                ),
            )),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Kind::String => "string",
            Kind::Secret => "secret",
            Kind::Bool => "bool",
            Kind::Number => "number",
            Kind::Select => "select",
            Kind::Multiselect => "multiselect",
            Kind::List => "list",
        }
    }

    fn setting_type(self) -> SettingType {
        match self {
            Kind::String => SettingType::String,
            Kind::Secret => SettingType::Secret,
            Kind::Bool => SettingType::Bool,
            Kind::Number => SettingType::Number,
            Kind::Select => SettingType::Select,
            Kind::Multiselect => SettingType::Multiselect,
            Kind::List => SettingType::List,
        }
    }
}

fn set_plugin_attr<T>(
    slot: &mut Option<T>,
    value: T,
    span: Span,
    name: &str,
) -> syn::Result<()> {
    if slot.is_some() {
        return Err(syn::Error::new(
            span,
            format!("duplicate plugin attribute '{name}'"),
        ));
    }
    *slot = Some(value);
    Ok(())
}

fn set_setting_attr<T>(
    slot: &mut Option<T>,
    value: T,
    span: Span,
    name: &str,
) -> syn::Result<()> {
    if slot.is_some() {
        return Err(syn::Error::new(
            span,
            format!("duplicate setting attribute '{name}'"),
        ));
    }
    *slot = Some(value);
    Ok(())
}

struct SettingDef {
    kind: Kind,
    span: Span,
    key: String,
    key_span: Span,
    label: String,
    label_span: Span,
    required: bool,
    default: Option<Value>,
    default_span: Option<Span>,
    options: Option<Vec<(String, String)>>,
    options_span: Option<Span>,
    description: Option<String>,
    description_span: Option<Span>,
    placeholder: Option<String>,
    placeholder_span: Option<Span>,
}

impl Parse for SettingDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let kind_ident: Ident = input.parse()?;
        let span = kind_ident.span();
        let kind = Kind::parse(&kind_ident.to_string(), span)?;
        let content;
        parenthesized!(content in input);

        let mut key: Option<(String, Span)> = None;
        let mut label: Option<(String, Span)> = None;
        let mut required: Option<bool> = None;
        let mut default: Option<(Value, Span)> = None;
        let mut options: Option<(Vec<(String, String)>, Span)> = None;
        let mut description: Option<(String, Span)> = None;
        let mut placeholder: Option<(String, Span)> = None;

        while !content.is_empty() {
            let name: Ident = content.parse()?;
            let attr_span = name.span();
            match name.to_string().as_str() {
                "required" => {
                    if required.is_some() {
                        return Err(syn::Error::new(
                            attr_span,
                            "duplicate setting attribute 'required'",
                        ));
                    }
                    let value = if content.peek(Token![=]) {
                        content.parse::<Token![=]>()?;
                        let lit: LitBool = content.parse()?;
                        lit.value()
                    } else {
                        true
                    };
                    required = Some(value);
                }
                "key" | "label" | "description" | "placeholder" => {
                    content.parse::<Token![=]>()?;
                    let lit: LitStr = content.parse()?;
                    let value = (lit.value(), lit.span());
                    let name = name.to_string();
                    match name.as_str() {
                        "key" => set_setting_attr(&mut key, value, attr_span, "key")?,
                        "label" => set_setting_attr(&mut label, value, attr_span, "label")?,
                        "description" => {
                            set_setting_attr(&mut description, value, attr_span, "description")?
                        }
                        "placeholder" => {
                            set_setting_attr(&mut placeholder, value, attr_span, "placeholder")?
                        }
                        _ => unreachable!(),
                    }
                }
                "default" => {
                    if kind == Kind::Secret {
                        return Err(syn::Error::new(
                            attr_span,
                            "secret settings must not have a default",
                        ));
                    }
                    if default.is_some() {
                        return Err(syn::Error::new(
                            attr_span,
                            "duplicate setting attribute 'default'",
                        ));
                    }
                    content.parse::<Token![=]>()?;
                    let value = parse_default(&content, kind, attr_span)?;
                    default = Some((value, attr_span));
                }
                "options" => {
                    if options.is_some() {
                        return Err(syn::Error::new(
                            attr_span,
                            "duplicate setting attribute 'options'",
                        ));
                    }
                    content.parse::<Token![=]>()?;
                    let parsed = parse_options(&content, attr_span)?;
                    options = Some((parsed, attr_span));
                }
                other => {
                    return Err(syn::Error::new(
                        attr_span,
                        format!("unknown setting attribute '{other}'"),
                    ));
                }
            }
            if !content.is_empty() {
                content.parse::<Token![,]>()?;
            }
        }

        let (key, key_span) = key.ok_or_else(|| {
            syn::Error::new(span, format!("{} setting requires key = \"...\"", kind.as_str()))
        })?;
        let (label, label_span) = label.ok_or_else(|| {
            syn::Error::new(span, format!("{} setting requires label = \"...\"", kind.as_str()))
        })?;
        let required = required.unwrap_or(false);

        Ok(SettingDef {
            kind,
            span,
            key,
            key_span,
            label,
            label_span,
            required,
            default: default.as_ref().map(|(v, _)| v.clone()),
            default_span: default.map(|(_, s)| s),
            options: options.as_ref().map(|(o, _)| o.clone()),
            options_span: options.map(|(_, s)| s),
            description: description.as_ref().map(|(d, _)| d.clone()),
            description_span: description.map(|(_, s)| s),
            placeholder: placeholder.as_ref().map(|(p, _)| p.clone()),
            placeholder_span: placeholder.map(|(_, s)| s),
        })
    }
}

fn parse_default(input: ParseStream, kind: Kind, span: Span) -> syn::Result<Value> {
    match kind {
        Kind::Secret => Err(syn::Error::new(
            span,
            "secret settings must not have a default",
        )),
        Kind::String | Kind::Select => {
            let lit: LitStr = input.parse()?;
            Ok(Value::String(lit.value()))
        }
        Kind::Bool => {
            let lit: LitBool = input.parse()?;
            Ok(Value::Bool(lit.value()))
        }
        Kind::Number => {
            let negative = if input.peek(Token![-]) {
                input.parse::<Token![-]>()?;
                true
            } else {
                false
            };
            let lit: Lit = input.parse()?;
            match lit {
                Lit::Int(int) => {
                    let raw = int.base10_parse::<i64>()?;
                    let value = if negative { -raw } else { raw };
                    Ok(Value::Number(value.into()))
                }
                Lit::Float(float) => {
                    let raw = float.base10_parse::<f64>()?;
                    let value = if negative { -raw } else { raw };
                    let number = serde_json::Number::from_f64(value).ok_or_else(|| {
                        syn::Error::new(float.span(), "number default must be finite")
                    })?;
                    Ok(Value::Number(number))
                }
                other => Err(syn::Error::new(
                    other.span(),
                    "number default must be an integer or float literal",
                )),
            }
        }
        Kind::Multiselect | Kind::List => {
            let inner;
            bracketed!(inner in input);
            let items: Punctuated<LitStr, Token![,]> =
                inner.parse_terminated(|parser: ParseStream| parser.parse::<LitStr>(), Token![,])?;
            Ok(Value::Array(
                items.into_iter().map(|lit| Value::String(lit.value())).collect(),
            ))
        }
    }
}

fn parse_options(input: ParseStream, span: Span) -> syn::Result<Vec<(String, String)>> {
    let inner;
    bracketed!(inner in input);
    let mut options = Vec::new();
    while !inner.is_empty() {
        let tuple;
        let paren = parenthesized!(tuple in inner);
        let value: LitStr = tuple.parse()?;
        tuple.parse::<Token![,]>()?;
        let label: LitStr = tuple.parse()?;
        if tuple.peek(Token![,]) {
            tuple.parse::<Token![,]>()?;
        }
        if !tuple.is_empty() {
            return Err(tuple.error("option must be a (\"value\", \"label\") tuple"));
        }
        if value.value().is_empty() || label.value().is_empty() {
            return Err(syn::Error::new(
                paren.span.join(),
                "option value and label must not be empty",
            ));
        }
        options.push((value.value(), label.value()));
        if !inner.is_empty() {
            inner.parse::<Token![,]>()?;
        }
    }
    if options.is_empty() {
        return Err(syn::Error::new(
            span,
            "options must be a non-empty list of (\"value\", \"label\") tuples",
        ));
    }
    Ok(options)
}

struct PluginArgs {
    id: String,
    id_span: Span,
    name: String,
    name_span: Span,
    description: String,
    description_span: Span,
    author: String,
    author_span: Span,
    license: String,
    license_span: Span,
    homepage: String,
    homepage_span: Span,
    api_version: String,
    api_version_span: Span,
    settings_entry: Option<(String, Span)>,
    section_title: Option<(String, Span)>,
    section_max_rows: Option<(u64, Span)>,
    http: Vec<(String, Span)>,
    secrets: Vec<(String, Span)>,
    settings: Vec<SettingDef>,
}

impl Parse for PluginArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut id = None;
        let mut name = None;
        let mut description = None;
        let mut author = None;
        let mut license = None;
        let mut homepage = None;
        let mut api_version: Option<(String, Span)> = None;
        let mut settings_entry = None;
        let mut section_title = None;
        let mut section_max_rows = None;
        let mut http: Option<Vec<(String, Span)>> = None;
        let mut secrets: Option<Vec<(String, Span)>> = None;
        let mut settings: Option<Vec<SettingDef>> = None;
        let mut seen_section = false;

        while !input.is_empty() {
            let attr: Ident = input.parse()?;
            let attr_span = attr.span();
            let attr_name = attr.to_string();
            match attr_name.as_str() {
                "id" | "name" | "description" | "author" | "license" | "homepage"
                | "api_version" | "settings_entry" => {
                    input.parse::<Token![=]>()?;
                    let lit: LitStr = input.parse()?;
                    let value = (lit.value(), lit.span());
                    match attr_name.as_str() {
                        "id" => set_plugin_attr(&mut id, value, attr_span, "id")?,
                        "name" => set_plugin_attr(&mut name, value, attr_span, "name")?,
                        "description" => {
                            set_plugin_attr(&mut description, value, attr_span, "description")?
                        }
                        "author" => {
                            set_plugin_attr(&mut author, value, attr_span, "author")?
                        }
                        "license" => {
                            set_plugin_attr(&mut license, value, attr_span, "license")?
                        }
                        "homepage" => {
                            set_plugin_attr(&mut homepage, value, attr_span, "homepage")?
                        }
                        "api_version" => {
                            set_plugin_attr(&mut api_version, value, attr_span, "api_version")?
                        }
                        "settings_entry" => {
                            set_plugin_attr(
                                &mut settings_entry,
                                value,
                                attr_span,
                                "settings_entry",
                            )?
                        }
                        _ => unreachable!(),
                    }
                }
                "http" => {
                    input.parse::<Token![=]>()?;
                    let items = parse_str_list(&input)?;
                    set_plugin_attr(&mut http, items, attr_span, "http")?;
                }
                "secrets" => {
                    input.parse::<Token![=]>()?;
                    let items = parse_str_list(&input)?;
                    set_plugin_attr(&mut secrets, items, attr_span, "secrets")?;
                }
                "settings" => {
                    input.parse::<Token![=]>()?;
                    let content;
                    bracketed!(content in input);
                    let items: Punctuated<SettingDef, Token![,]> =
                        content.parse_terminated(SettingDef::parse, Token![,])?;
                    set_plugin_attr(
                        &mut settings,
                        items.into_iter().collect(),
                        attr_span,
                        "settings",
                    )?;
                }
                "section" => {
                    if seen_section {
                        return Err(syn::Error::new(
                            attr_span,
                            "duplicate plugin attribute 'section'",
                        ));
                    }
                    seen_section = true;
                    let content;
                    parenthesized!(content in input);
                    while !content.is_empty() {
                        let field: Ident = content.parse()?;
                        let field_span = field.span();
                        content.parse::<Token![=]>()?;
                        match field.to_string().as_str() {
                            "title" => {
                                let lit: LitStr = content.parse()?;
                                if section_title.is_some() {
                                    return Err(syn::Error::new(
                                        field_span,
                                        "duplicate section attribute 'title'",
                                    ));
                                }
                                section_title = Some((lit.value(), lit.span()));
                            }
                            "max_rows" => {
                                let lit: LitInt = content.parse()?;
                                if section_max_rows.is_some() {
                                    return Err(syn::Error::new(
                                        field_span,
                                        "duplicate section attribute 'max_rows'",
                                    ));
                                }
                                section_max_rows =
                                    Some((lit.base10_parse::<u64>()?, lit.span()));
                            }
                            other => {
                                return Err(syn::Error::new(
                                    field_span,
                                    format!(
                                        "unknown section attribute '{other}' (expected title, max_rows)"
                                    ),
                                ));
                            }
                        }
                        if !content.is_empty() {
                            content.parse::<Token![,]>()?;
                        }
                    }
                }
                other => {
                    return Err(syn::Error::new(
                        attr_span,
                        format!("unknown plugin attribute '{other}'"),
                    ));
                }
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }

        let require = |opt: Option<(String, Span)>, what: &str| -> syn::Result<(String, Span)> {
            opt.ok_or_else(|| {
                syn::Error::new(
                    Span::call_site(),
                    format!("#[devosd::plugin] requires {what} = \"...\""),
                )
            })
        };
        let (id, id_span) = require(id, "id")?;
        let (name, name_span) = require(name, "name")?;
        let (description, description_span) = require(description, "description")?;
        let (author, author_span) = require(author, "author")?;
        let (license, license_span) = require(license, "license")?;
        let (homepage, homepage_span) = require(homepage, "homepage")?;
        let (api_version, api_version_span) =
            api_version.unwrap_or_else(|| ("^2.0.0".to_string(), Span::call_site()));

        Ok(PluginArgs {
            id,
            id_span,
            name,
            name_span,
            description,
            description_span,
            author,
            author_span,
            license,
            license_span,
            homepage,
            homepage_span,
            api_version,
            api_version_span,
            settings_entry,
            section_title,
            section_max_rows,
            http: http.unwrap_or_default(),
            secrets: secrets.unwrap_or_default(),
            settings: settings.unwrap_or_default(),
        })
    }
}

fn parse_str_list(input: ParseStream) -> syn::Result<Vec<(String, Span)>> {
    let content;
    bracketed!(content in input);
    let items: Punctuated<LitStr, Token![,]> =
        content.parse_terminated(|parser: ParseStream| parser.parse::<LitStr>(), Token![,])?;
    Ok(items
        .into_iter()
        .map(|lit| (lit.value(), lit.span()))
        .collect())
}

fn jstr(value: &str) -> String {
    serde_json::to_string(value).expect("string serialization cannot fail")
}

fn chars_len(value: &str) -> usize {
    value.chars().count()
}

fn is_kebab_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

fn is_key_like(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    value.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn is_hostname(value: &str) -> bool {
    if value.is_empty() || value.len() > 253 {
        return false;
    }
    value.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'
            })
            && !label.starts_with('-')
            && !label.ends_with('-')
    })
}

fn setting_to_field(setting: &SettingDef) -> SettingField {
    SettingField {
        key: setting.key.clone(),
        label: setting.label.clone(),
        ty: setting.kind.setting_type(),
        required: setting.required,
        default: setting.default.clone(),
        options: setting.options.as_ref().map(|options| {
            options
                .iter()
                .map(|(value, label)| SettingOption::new(value, label))
                .collect()
        }),
        description: setting.description.clone(),
        placeholder: setting.placeholder.clone(),
    }
}

fn setting_error_span(setting: &SettingDef, message: &str) -> Span {
    if message.contains(": key ") {
        setting.key_span
    } else if message.contains(": label ") {
        setting.label_span
    } else if message.contains(": description ") {
        setting.description_span.unwrap_or(setting.span)
    } else if message.contains(": placeholder ") {
        setting.placeholder_span.unwrap_or(setting.span)
    } else if message.contains(": option ")
        || message.contains("fields require non-empty options")
        || message.contains("options are only allowed")
    {
        setting.options_span.unwrap_or(setting.span)
    } else if message.contains("default") {
        setting.default_span.unwrap_or(setting.span)
    } else {
        setting.span
    }
}

fn validate_args(args: &PluginArgs, version: &str) -> syn::Result<String> {
    if !is_kebab_id(&args.id) {
        return Err(syn::Error::new(
            args.id_span,
            "id must be lowercase kebab-case (^[a-z0-9]+(?:-[a-z0-9]+)*$, 1-64 chars)",
        ));
    }
    if args.name.is_empty() || chars_len(&args.name) > 80 {
        return Err(syn::Error::new(
            args.name_span,
            "name must be 1-80 characters",
        ));
    }
    if args.description.is_empty() || chars_len(&args.description) > 500 {
        return Err(syn::Error::new(
            args.description_span,
            "description must be 1-500 characters",
        ));
    }
    if args.author.is_empty() || chars_len(&args.author) > 100 {
        return Err(syn::Error::new(
            args.author_span,
            "author must be 1-100 characters",
        ));
    }
    if args.license.is_empty() || chars_len(&args.license) > 100 {
        return Err(syn::Error::new(
            args.license_span,
            "license must be 1-100 characters",
        ));
    }
    if !args.homepage.starts_with("https://")
        || args.homepage.len() <= "https://".len()
        || args.homepage.len() > 300
        || args.homepage.chars().any(char::is_whitespace)
    {
        return Err(syn::Error::new(
            args.homepage_span,
            "homepage must be an https:// URL without whitespace (max 300 chars)",
        ));
    }
    if args.api_version.is_empty()
        || args.api_version.len() > 64
        || !args.api_version.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '.' | '*' | '^' | '~' | '<' | '>' | '=' | '|' | '+' | '-' | ' ')
        })
    {
        return Err(syn::Error::new(
            args.api_version_span,
            "api_version must be a non-empty SemVer range string (max 64 chars)",
        ));
    }
    if let Some((path, path_span)) = &args.settings_entry {
        if let Err(message) = validate_settings_entry(path, "plugin.wasm") {
            return Err(syn::Error::new(*path_span, message));
        }
    }
    let (section_title, section_title_span) = args.section_title.as_ref().ok_or_else(|| {
        syn::Error::new(
            Span::call_site(),
            "#[devosd::plugin] requires section(title = \"...\", max_rows = N)",
        )
    })?;
    if section_title.is_empty() || chars_len(section_title) > 64 {
        return Err(syn::Error::new(
            *section_title_span,
            "section title must be 1-64 characters",
        ));
    }
    let (max_rows, max_rows_span) = args.section_max_rows.ok_or_else(|| {
        syn::Error::new(
            Span::call_site(),
            "#[devosd::plugin] requires section(title = \"...\", max_rows = N)",
        )
    })?;
    if !(1..=64).contains(&max_rows) {
        return Err(syn::Error::new(
            max_rows_span,
            "section max_rows must be between 1 and 64",
        ));
    }

    let mut seen_http = Vec::new();
    for (host, span) in &args.http {
        if !is_hostname(host) {
            return Err(syn::Error::new(
                *span,
                format!("http capability '{host}' must be a lowercase hostname (no scheme, port or path)"),
            ));
        }
        if seen_http.contains(host) {
            return Err(syn::Error::new(
                *span,
                format!("duplicate http capability '{host}'"),
            ));
        }
        seen_http.push(host.clone());
    }
    let mut seen_secrets = Vec::new();
    for (secret, span) in &args.secrets {
        if !is_key_like(secret) {
            return Err(syn::Error::new(
                *span,
                format!("secret name '{secret}' must match ^[a-z0-9][a-z0-9_-]*$ (max 64 chars)"),
            ));
        }
        if seen_secrets.contains(secret) {
            return Err(syn::Error::new(
                *span,
                format!("duplicate secret capability '{secret}'"),
            ));
        }
        seen_secrets.push(secret.clone());
    }

    let mut keys: Vec<&str> = Vec::new();
    for setting in &args.settings {
        let field = setting_to_field(setting);
        if let Err(message) = field.validate() {
            return Err(syn::Error::new(
                setting_error_span(setting, &message),
                message,
            ));
        }
        if keys.contains(&setting.key.as_str()) {
            return Err(syn::Error::new(
                setting.key_span,
                format!("duplicate setting key '{}'", setting.key),
            ));
        }
        keys.push(&setting.key);
    }

    let settings_json = args
        .settings
        .iter()
        .map(|setting| {
            let mut parts = vec![
                format!("\"key\":{}", jstr(&setting.key)),
                format!("\"label\":{}", jstr(&setting.label)),
                format!("\"type\":{}", jstr(setting.kind.as_str())),
                format!("\"required\":{}", setting.required),
            ];
            if let Some(default) = &setting.default {
                parts.push(format!("\"default\":{}", default));
            }
            if let Some(options) = &setting.options {
                let rendered: Vec<String> = options
                    .iter()
                    .map(|(value, label)| {
                        format!(
                            "{{\"value\":{},\"label\":{}}}",
                            jstr(value),
                            jstr(label)
                        )
                    })
                    .collect();
                parts.push(format!("\"options\":[{}]", rendered.join(",")));
            }
            if let Some(description) = &setting.description {
                parts.push(format!("\"description\":{}", jstr(description)));
            }
            if let Some(placeholder) = &setting.placeholder {
                parts.push(format!("\"placeholder\":{}", jstr(placeholder)));
            }
            format!("{{{}}}", parts.join(","))
        })
        .collect::<Vec<_>>()
        .join(",");

    let http_json = args
        .http
        .iter()
        .map(|(host, _)| jstr(host))
        .collect::<Vec<_>>()
        .join(",");

    let mut secrets = args
        .secrets
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>();
    for setting in &args.settings {
        if setting.kind == Kind::Secret && !secrets.contains(&setting.key) {
            secrets.push(setting.key.clone());
        }
    }
    let secrets_json = secrets
        .iter()
        .map(|name| jstr(name))
        .collect::<Vec<_>>()
        .join(",");

    let settings_entry_json = match &args.settings_entry {
        Some((path, _)) => format!(",\"settingsEntry\":{}", jstr(path)),
        None => String::new(),
    };

    let manifest = format!(
        "{{\"id\":{},\"name\":{},\"version\":{},\"apiVersion\":{},\"description\":{},\"author\":{},\"license\":{},\"homepage\":{},\"runtime\":\"wasm\",\"entry\":\"plugin.wasm\"{},\"capabilities\":{{\"http\":[{}],\"secrets\":[{}]}},\"settings\":[{}],\"section\":{{\"title\":{},\"maxRows\":{}}}}}",
        jstr(&args.id),
        jstr(&args.name),
        jstr(version),
        jstr(&args.api_version),
        jstr(&args.description),
        jstr(&args.author),
        jstr(&args.license),
        jstr(&args.homepage),
        settings_entry_json,
        http_json,
        secrets_json,
        settings_json,
        jstr(section_title),
        max_rows,
    );
    Ok(manifest)
}

/// Generates a complete DevOsd WASM v2 plugin (plugin model v2) from a fetch function.
///
/// ```ignore
/// #[devosd::plugin(
///     id = "my-plugin",
///     name = "My Plugin",
///     description = "What the plugin shows.",
///     author = "you",
///     license = "MIT",
///     homepage = "https://github.com/you/my-plugin",
///     api_version = "^2.0.0",
///     section(title = "My Plugin", max_rows = 5),
///     http = ["api.example.com"],
///     settings_entry = "web/settings.html",
///     secrets = ["api_token"],
///     settings = [
///         secret(key = "api_token", label = "API token", required, placeholder = "token"),
///         string(key = "user", label = "User", default = "me"),
///         bool(key = "enabled", label = "Enabled", default = true),
///         number(key = "limit", label = "Limit", default = 5),
///         select(key = "mode", label = "Mode", options = [("a", "A"), ("b", "B")], default = "a"),
///         multiselect(key = "fields", label = "Fields", options = [("x", "X")], default = ["x"]),
///         list(key = "tags", label = "Tags", default = ["a"]),
///     ],
/// )]
/// fn fetch(ctx: &devosd::Context) -> devosd::Result<devosd::View> {
///     let _ = ctx;
///     Ok(devosd::View::new().with_summary("Ready", devosd::Tone::Ok))
/// }
/// ```
///
/// The generated Manifest v2 JSON is embedded in the compiled WASM module between the markers
/// `\0devosd:manifest:v2\0` and `\0devosd:manifest:end\0`; `cargo devosd build` extracts it and
/// writes `dist/devosd-plugin.json`.
#[proc_macro_attribute]
pub fn plugin(attr: TokenStream, item: TokenStream) -> TokenStream {
    let args = parse_macro_input!(attr as PluginArgs);
    let fetch_fn = parse_macro_input!(item as ItemFn);
    match expand(args, fetch_fn) {
        Ok(tokens) => tokens.into(),
        Err(err) => err.to_compile_error().into(),
    }
}

fn expand(args: PluginArgs, fetch_fn: ItemFn) -> syn::Result<TokenStream2> {
    if fetch_fn.sig.asyncness.is_some() {
        return Err(syn::Error::new(
            fetch_fn.sig.asyncness.unwrap().span,
            "#[devosd::plugin] fetch function must be synchronous",
        ));
    }
    if !fetch_fn.sig.generics.params.is_empty() {
        return Err(syn::Error::new(
            fetch_fn.sig.generics.span(),
            "#[devosd::plugin] fetch function must not be generic",
        ));
    }
    if fetch_fn.sig.inputs.len() != 1 {
        return Err(syn::Error::new(
            fetch_fn.sig.inputs.span(),
            "#[devosd::plugin] fetch function must take exactly one parameter: ctx: &Context",
        ));
    }

    let version = std::env::var("CARGO_PKG_VERSION").map_err(|_| {
        syn::Error::new(
            Span::call_site(),
            "CARGO_PKG_VERSION is not set; cannot determine plugin version",
        )
    })?;
    let manifest = validate_args(&args, &version)?;
    let max_rows = args
        .section_max_rows
        .map(|(rows, _)| rows)
        .unwrap_or(1) as usize;

    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"\0devosd:manifest:v2\0");
    bytes.extend_from_slice(manifest.as_bytes());
    bytes.extend_from_slice(b"\0devosd:manifest:end\0");

    let bytes_lit = Literal::byte_string(&bytes);
    let bytes_len = bytes.len();
    let manifest_lit = Literal::string(&manifest);
    let fetch_ident = &fetch_fn.sig.ident;

    Ok(quote! {
        #fetch_fn

        #[doc(hidden)]
        pub const DEVOSD_MANIFEST_JSON: &str = #manifest_lit;

        #[doc(hidden)]
        #[used]
        static __DEVOSD_MANIFEST_EMBED: [u8; #bytes_len] = *#bytes_lit;

        #[doc(hidden)]
        #[unsafe(export_name = "devosd_alloc")]
        pub extern "C" fn __devosd_alloc_export(len: i32) -> i32 {
            unsafe { ::devosd::__private::alloc(len) }
        }

        #[doc(hidden)]
        #[unsafe(export_name = "devosd_free")]
        pub extern "C" fn __devosd_free_export(ptr: i32, len: i32) {
            unsafe { ::devosd::__private::free(ptr, len) }
        }

        #[doc(hidden)]
        #[unsafe(export_name = "devosd_fetch")]
        pub extern "C" fn __devosd_fetch_export(input_ptr: i32, input_len: i32) -> i32 {
            ::devosd::__private::run_fetch(
                input_ptr,
                input_len,
                #max_rows,
                &__DEVOSD_MANIFEST_EMBED,
                #fetch_ident,
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"id = "demo", name = "Demo", description = "Demo plugin", author = "tester", license = "MIT", homepage = "https://example.com/demo", api_version = "^2.0.0", section(title = "Demo", max_rows = 5), settings = []"#;

    fn parse_args(text: &str) -> syn::Result<PluginArgs> {
        syn::parse_str(text)
    }

    fn parse_err(text: &str) -> String {
        match parse_args(text) {
            Ok(_) => panic!("expected attribute parse error"),
            Err(err) => err.to_string(),
        }
    }

    fn manifest_for(text: &str) -> syn::Result<String> {
        let args = parse_args(text)?;
        validate_args(&args, "1.0.0")
    }

    fn manifest_err(text: &str) -> String {
        match manifest_for(text) {
            Ok(_) => panic!("expected validation error"),
            Err(err) => err.to_string(),
        }
    }

    #[test]
    fn accepts_valid_args_and_renders_manifest_v2() {
        let manifest = manifest_for(BASE).unwrap();
        assert!(manifest.contains("\"id\":\"demo\""));
        assert!(manifest.contains("\"version\":\"1.0.0\""));
        assert!(manifest.contains("\"runtime\":\"wasm\""));
        assert!(manifest.contains("\"entry\":\"plugin.wasm\""));
        assert!(manifest.contains("\"apiVersion\":\"^2.0.0\""));
        assert!(!manifest.contains("refreshSeconds"));
    }

    #[test]
    fn defaults_api_version_to_v2() {
        let attr = BASE.replace("api_version = \"^2.0.0\", ", "");
        let manifest = manifest_for(&attr).unwrap();
        assert!(manifest.contains("\"apiVersion\":\"^2.0.0\""));
    }

    #[test]
    fn accepts_optional_settings_entry_for_wasm() {
        let manifest = manifest_for(BASE).unwrap();
        assert!(!manifest.contains("\"settingsEntry\""));

        let attr = BASE.replace(
            "section(",
            "settings_entry = \"web/settings.html\", section(",
        );
        let manifest = manifest_for(&attr).unwrap();
        assert!(manifest.contains("\"entry\":\"plugin.wasm\""));
        assert!(manifest.contains("\"settingsEntry\":\"web/settings.html\""));

        let nested = BASE.replace(
            "section(",
            "settings_entry = \"web/pages/settings.html\", section(",
        );
        assert!(manifest_for(&nested).is_ok());

        let duplicate = BASE.replace(
            "section(",
            "settings_entry = \"web/a.html\", settings_entry = \"web/b.html\", section(",
        );
        assert!(parse_err(&duplicate).contains("duplicate plugin attribute 'settings_entry'"));
    }

    #[test]
    fn rejects_invalid_settings_entry_paths() {
        for (path, needle) in [
            ("settings.html", "path under \"web/\""),
            ("web/settings.htm", "must end in .html"),
            ("web/../settings.html", "traversal"),
            ("web/.hidden.html", "hidden path segment"),
            ("web/CON.html", "reserved Windows device name"),
            ("web/settings.html ", "must end in .html"),
            ("web/settings /page.html", "trailing dot or space"),
        ] {
            let attr = BASE.replace(
                "section(",
                &format!("settings_entry = \"{path}\", section("),
            );
            let error = manifest_err(&attr);
            assert!(
                error.contains(needle),
                "path {path:?}: error {error:?} missing {needle:?}"
            );
        }
    }

    #[test]
    fn rejects_unknown_legacy_refresh_seconds_attribute() {
        let attr = BASE.replace("section(", "refresh_seconds = 60, section(");
        assert!(parse_err(&attr).contains("unknown plugin attribute 'refresh_seconds'"));
    }

    #[test]
    fn rejects_bad_id_pattern() {
        let attr = BASE.replace("id = \"demo\"", "id = \"Bad_ID\"");
        assert!(manifest_err(&attr).contains("id must be lowercase kebab-case"));
    }

    #[test]
    fn rejects_duplicate_setting_keys() {
        let attr = BASE.replace(
            "settings = []",
            r#"settings = [string(key = "same", label = "One"), string(key = "same", label = "Two")]"#,
        );
        assert!(manifest_err(&attr).contains("duplicate setting key 'same'"));
    }

    #[test]
    fn rejects_secret_with_default() {
        let attr = BASE.replace(
            "settings = []",
            r#"settings = [secret(key = "token", label = "Token", default = "oops")]"#,
        );
        assert!(parse_err(&attr).contains("secret settings must not have a default"));
    }

    #[test]
    fn rejects_section_max_rows_out_of_range() {
        let attr = BASE.replace("max_rows = 5", "max_rows = 65");
        assert!(manifest_err(&attr).contains("section max_rows must be between 1 and 64"));
    }

    #[test]
    fn rejects_homepage_with_whitespace() {
        let attr = BASE.replace(
            "homepage = \"https://example.com/demo\"",
            "homepage = \"https://example.com/my plugin\"",
        );
        assert!(manifest_err(&attr).contains("homepage must be an https:// URL without whitespace"));
    }

    #[test]
    fn rejects_select_default_not_in_options() {
        let attr = BASE.replace(
            "settings = []",
            r#"settings = [select(key = "mode", label = "Mode", options = [("open", "Open")], default = "closed")]"#,
        );
        assert!(manifest_err(&attr).contains("default 'closed' is not one of the select options"));
    }

    #[test]
    fn rejects_duplicate_plugin_and_setting_attributes() {
        let attr = BASE.replace("id = \"demo\"", "id = \"demo\", id = \"other\"");
        assert!(parse_err(&attr).contains("duplicate plugin attribute 'id'"));

        let attr = BASE.replace(
            "settings = []",
            r#"settings = [string(key = "a", key = "b", label = "A")]"#,
        );
        assert!(parse_err(&attr).contains("duplicate setting attribute 'key'"));

        let attr = BASE.replace(
            "settings = []",
            r#"settings = [string(key = "a", label = "A", label = "B")]"#,
        );
        assert!(parse_err(&attr).contains("duplicate setting attribute 'label'"));
    }

    #[test]
    fn macro_and_setting_field_validation_agree() {
        let attr = BASE.replace(
            "settings = []",
            r#"settings = [select(key = "mode", label = "Mode", options = [("open", "Open")], default = "closed")]"#,
        );
        let macro_error = manifest_err(&attr);
        let field_error = SettingField::new("mode", "Mode", SettingType::Select)
            .with_default("closed")
            .with_options(vec![SettingOption::new("open", "Open")])
            .validate()
            .unwrap_err();
        assert_eq!(macro_error, field_error);

        let long_value = "x".repeat(121);
        let attr = BASE.replace(
            "settings = []",
            &format!(
                r#"settings = [select(key = "mode", label = "Mode", options = [("{}", "Long")])]"#,
                long_value
            ),
        );
        let macro_error = manifest_err(&attr);
        let field_error = SettingField::new("mode", "Mode", SettingType::Select)
            .with_options(vec![SettingOption::new(long_value, "Long")])
            .validate()
            .unwrap_err();
        assert_eq!(macro_error, field_error);
    }
}
