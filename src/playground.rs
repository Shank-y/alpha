//! Hostless playground protocol. Uses Alpha's real compiler, semantic model,
//! module library, VM and checked app bundle. No filesystem or network grants.
use crate::{app, core, modules, Diagnostic};
use serde::Deserialize;
use serde_json::{json, Value as Json};

pub const SOURCE_LIMIT: usize = 262_144;
pub const REQUEST_LIMIT: usize = 1_048_576;
pub const RUNTIME_LIMIT: usize = 4_194_304;
pub const RESPONSE_LIMIT: usize = 6_291_456;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Format {
    Core,
    Model,
    Prompt,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Info,
    Validate {
        format: Format,
        source: String,
    },
    Run {
        format: Format,
        source: String,
        #[serde(default)]
        inputs: Vec<String>,
    },
    Convert {
        format: Format,
        source: String,
    },
    ModuleSearch {
        #[serde(default)]
        query: String,
    },
    ModuleInspect {
        id: String,
    },
    ModuleGenerate {
        id: String,
        #[serde(default = "empty_object")]
        config: Json,
        #[serde(default)]
        title: Option<String>,
        #[serde(default = "light")]
        theme: String,
        #[serde(default)]
        app: bool,
    },
    AppExport {
        format: Format,
        source: String,
    },
    AppRefine {
        previous: String,
        instruction: String,
    },
}
fn empty_object() -> Json {
    json!({})
}
fn light() -> String {
    "light".into()
}
fn bad(message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, message)
}
fn check_source(source: &str) -> Result<(), Diagnostic> {
    if source.len() > SOURCE_LIMIT {
        Err(bad("playground source exceeds 256 KiB limit"))
    } else {
        Ok(())
    }
}
fn program(format: Format, source: &str) -> Result<core::ir::Program, Diagnostic> {
    check_source(source)?;
    match format {
        Format::Core => core::compile(source),
        Format::Model => core::model::Document::from_compact(source)?.compile(),
        Format::Prompt => crate::prompt::emit::compile(source),
    }
}
fn limits() -> core::Limits {
    core::Limits {
        max_steps: 250_000,
        max_host_calls: 0,
        max_call_depth: 64,
        max_stack_values: 4096,
        max_value_items: 16_384,
        max_text_bytes: SOURCE_LIMIT,
        max_output_bytes: 65_536,
        max_value_depth: 32,
    }
}
fn module_id(id: &str) -> Result<(), Diagnostic> {
    if id.is_empty() || id.len() > 128 {
        Err(bad("module address limit"))
    } else {
        Ok(())
    }
}
#[derive(Default)]
pub struct Playground {
    runtime: Option<Vec<u8>>,
}
impl Playground {
    /// Only the trusted browser worker calls this with the matching build asset.
    /// The language/program never controls this buffer.
    pub fn set_runtime(&mut self, bytes: Vec<u8>) -> Result<(), Diagnostic> {
        self.runtime = None;
        if bytes.len() > RUNTIME_LIMIT || !bytes.starts_with(b"\0asm\x01\0\0\0") {
            return Err(bad("matching browser runtime unavailable"));
        }
        self.runtime = Some(bytes);
        Ok(())
    }
    pub fn reply(&self, request: &[u8]) -> Json {
        match self.dispatch(request) {
            Ok(value) => json!({"ok":true,"result":value}),
            Err(d) => json!({"ok":false,"diagnostic":{"line":d.line,"message":d.message}}),
        }
    }
    fn dispatch(&self, bytes: &[u8]) -> Result<Json, Diagnostic> {
        if bytes.len() > REQUEST_LIMIT {
            return Err(bad("playground request exceeds 1 MiB limit"));
        }
        let request: Request =
            serde_json::from_slice(bytes).map_err(|_| bad("invalid playground request"))?;
        match request {
            Request::Info => Ok(json!({
                "version":env!("CARGO_PKG_VERSION"),
                "mode":"browser-local; no host capabilities",
                "limits":{"source_bytes":SOURCE_LIMIT,"input_count":32,"input_bytes":16_384,"steps":limits().max_steps,"output_bytes":limits().max_output_bytes},
                "formats":["core","model","prompt"], "module_count":modules::list(None)?["total"],
                "page_properties": crate::prompt::properties::catalog(),
                "terminology_targets":crate::prompt::terminology::targets(),
                "app_export_available":self.runtime.is_some()
            })),
            Request::Validate { format, source } => {
                let p = program(format, &source)?;
                Ok(
                    json!({"validated":true,"executed":false,"functions":p.functions().len(),"instructions":p.main().instructions().len()}),
                )
            }
            Request::Run {
                format,
                source,
                inputs,
            } => {
                if inputs.len() > 32 || inputs.iter().any(|v| v.len() > 16_384) {
                    return Err(bad("playground input count or byte limit"));
                }
                if matches!(format, Format::Prompt) {
                    return Err(bad(
                        "Natural prompt mode creates an app; use Build & preview",
                    ));
                }
                let p = program(format, &source)?;
                let result = core::execute(&p, &inputs, limits())?;
                Ok(
                    json!({"output":result.output,"return":result.return_value.to_string(),"steps":result.steps,"inputs_consumed":result.inputs_consumed}),
                )
            }
            Request::Convert { format, source } => {
                check_source(&source)?;
                let (format, result) = match format {
                    Format::Core => (
                        "model",
                        core::model::Document::from_source(&source)?.compact(),
                    ),
                    Format::Model => (
                        "core",
                        core::model::Document::from_compact(&source)?.english(),
                    ),
                    Format::Prompt => ("core", crate::prompt::emit::source(&source)?),
                };
                check_source(&result)?;
                Ok(json!({"format":format,"source":result}))
            }
            Request::ModuleSearch { query } => {
                if query.len() > 256 {
                    return Err(bad("module query exceeds 256 bytes"));
                }
                modules::list(Some(&query))
            }
            Request::ModuleInspect { id } => {
                module_id(&id)?;
                let mut info = modules::inspect(&id)?;
                let kind = info["kind"].as_str().unwrap_or("");
                info["browser_scope"] = json!(match kind {
                    "bundle" => "native multi-file project; use the installed CLI",
                    "host" => "native host permissions required; source only here",
                    "app" | "view" | "logic" => "hostless playground where supported",
                    _ => "not available",
                });
                Ok(info)
            }
            Request::ModuleGenerate {
                id,
                config,
                title,
                theme,
                app,
            } => {
                module_id(&id)?;
                let info = modules::inspect(&id)?;
                let kind = info["kind"].as_str().unwrap_or("");
                if kind == "bundle" {
                    return Err(bad("multi-file module requires the installed Alpha CLI"));
                }
                if kind == "host" && app {
                    return Err(bad("permissioned host module is native source only"));
                }
                let source = modules::generate(&id, &config, title.as_deref(), &theme, app)?;
                check_source(&source)?;
                Ok(json!({"source":source,"format":"core","native_only":kind=="host"}))
            }
            Request::AppExport { format, source } => self.export(format, &source),
            Request::AppRefine {
                previous,
                instruction,
            } => {
                use crate::prompt::revision::Resolution;
                match crate::prompt::revision::resolve(&previous, &instruction)? {
                    Resolution::Ready { prompt } => {
                        let mut export = self.export(Format::Prompt, &prompt)?;
                        export["status"] = json!("ready");
                        export["resolved_prompt"] = json!(prompt);
                        Ok(export)
                    }
                    Resolution::Clarify { question, choices } => {
                        let choices = choices
                            .into_iter()
                            .map(|c| json!({"label":c.label,"instruction":c.instruction}))
                            .collect::<Vec<_>>();
                        Ok(json!({"status":"clarify","question":question,"choices":choices}))
                    }
                }
            }
        }
    }

    fn export(&self, format: Format, source: &str) -> Result<Json, Diagnostic> {
        let runtime = self
            .runtime
            .as_ref()
            .ok_or_else(|| bad("matching browser runtime unavailable"))?;
        check_source(source)?;
        let (p, generated, verification, editable, interactive) =
            if matches!(format, Format::Prompt) {
                let built = crate::prompt::emit::build(source)?;
                (
                    built.program,
                    Some(built.source),
                    Some(built.verification),
                    built.editable,
                    built.interactive,
                )
            } else {
                (program(format, source)?, None, None, false, false)
            };
        // Only a generated prompt with a checked local CSV control gets
        // the preview's download-only sandbox token. Raw Core previews
        // retain the original sandbox. No storage or API grants.
        fn local_download(node: &Json) -> bool {
            node["local_download"] == true
                || node["children"]
                    .as_array()
                    .is_some_and(|children| children.iter().any(local_download))
        }
        let downloads = matches!(format, Format::Prompt)
            && local_download(&app::App::new(p.clone())?.response()["view"]);
        let html = app::bundle::build(p, runtime, false)?;
        Ok(
            json!({"html":html,"host_access":false, "storage":false,"local_downloads":downloads,"generated_source":generated,"verification":verification,"editable":editable,"interactive":interactive}),
        )
    }
}
