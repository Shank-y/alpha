use alpha_lang::{
    compile, core,
    encoding::WordId,
    input as bounded, parse,
    semantics::{lookup_word, Keyword},
    vocabulary::Vocabulary,
};
use std::{
    env, fs,
    io::{BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

fn is_web(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .and_then(|l| l.split_whitespace().next())
        .is_some_and(|word| {
            word.eq_ignore_ascii_case("WEBSITE") || word.eq_ignore_ascii_case("PAGE")
        })
}
type CliResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
fn model_error(d: alpha_lang::Diagnostic) -> Box<dyn std::error::Error> {
    if d.line == 0 {
        d.message.into()
    } else {
        format!("Instruction @{}: {}", d.line, d.message).into()
    }
}
// The source stream is separate from runtime INPUT(), which uses --input.
fn read_source(path: &str) -> std::io::Result<String> {
    bounded::source(path)
}

fn run_model(args: &[&str]) -> CliResult {
    use core::model::Document;
    let load = |path: &str| -> CliResult<Document> {
        Document::from_compact(&bounded::text_file(path)?).map_err(model_error)
    };
    match args {
        ["import", input, output] => {
            let doc = Document::from_source(&read_source(input)?).map_err(|d| {
                if d.line == 0 {
                    d.message
                } else {
                    d.to_string()
                }
            })?;
            fs::write(output, doc.compact())?;
        }
        ["render", input, output] => fs::write(output, load(input)?.english())?,
        ["view", input] => {
            let doc = load(input)?;
            // The annotated render is available separately for stable-ID editing.
            print!("{}", doc.view());
        }
        ["check", input] => {
            load(input)?;
            println!("Valid Alpha semantic model");
        }
        ["fingerprint", input] => println!("{}", load(input)?.fingerprint()),
        ["patch", input, patch, output] => {
            let doc = load(input)?
                .patch(&bounded::text_file(patch)?)
                .map_err(model_error)?;
            fs::write(output, doc.compact())?;
        }
        ["run", input, options @ ..] => {
            let program = load(input)?.compile().map_err(model_error)?;
            let options = run_options(options)?;
            let result = execute_program(&program, &options).map_err(model_error)?;
            print!("{}", result.output);
            if options.show_return {
                println!("Return: {}", result.return_value);
            }
        }
        ["build", input, output] => {
            let program = load(input)?.compile().map_err(model_error)?;
            fs::write(
                output,
                core::bytecode::encode(&program).map_err(model_error)?,
            )?;
        }
        ["catalog", options @ ..] => catalog(options)?,
        _ => {
            return Err(
                "use alpha model import|render|view|check|fingerprint|patch|run|build|catalog"
                    .into(),
            )
        }
    }
    Ok(())
}
fn catalog(args: &[&str]) -> CliResult {
    use core::{library, model::CATALOG};
    let mut json = false;
    let mut search = None;
    let mut inspect = None;
    let mut module = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--json" if !json => json = true,
            "--search" if search.is_none() => {
                i += 1;
                search = Some(
                    args.get(i)
                        .ok_or("--search requires a query")?
                        .to_ascii_lowercase(),
                );
            }
            "--inspect" if inspect.is_none() => {
                i += 1;
                inspect = Some(
                    *args
                        .get(i)
                        .ok_or("--inspect requires a function name or builtin ID")?,
                );
            }
            "--module" if module.is_none() => {
                i += 1;
                module = Some(*args.get(i).ok_or("--module requires a name")?);
            }
            flag => return Err(format!("unknown or repeated catalog option {flag}").into()),
        }
        i += 1;
    }
    if search.is_some() && inspect.is_some() {
        return Err("--search and --inspect are mutually exclusive".into());
    }
    if let Some(m) = module {
        if !matches!(m, "core" | "math" | "text" | "data" | "host")
            && !library::MODULES.iter().any(|s| s.name == m)
        {
            return Err(format!("unknown catalog module or category {m}").into());
        }
    }
    let matches = |s: &str| {
        search.as_ref().is_none_or(|q| {
            let haystack = s.to_ascii_lowercase();
            q.split_whitespace().all(|word| haystack.contains(word))
        })
    };
    let mut native = Vec::new();
    let mut hosts = Vec::new();
    let mut matched = 0;
    for (b, n, description) in CATALOG {
        let category = library::builtin_category(b.id());
        if module.is_some_and(|m| m != category)
            || inspect
                .is_some_and(|q| !q.eq_ignore_ascii_case(n) && q.parse::<u8>().ok() != Some(b.id()))
            || !matches(&format!("{n} {description} {category}"))
        {
            continue;
        }
        matched += 1;
        if let Some(sig) = b.host_signature() {
            if json {
                let params = sig
                    .parameters
                    .iter()
                    .map(|t| format!("{:?}", t.to_string()))
                    .collect::<Vec<_>>()
                    .join(",");
                hosts.push(format!("{{\"id\":{},\"name\":{:?},\"arity\":{},\"description\":{:?},\"category\":\"host\",\"parameters\":[{}],\"returns\":{:?},\"permission\":{:?}}}", b.id(), n, b.arity(), description, params, sig.returns.to_string(), sig.permission));
            } else {
                println!(
                    "{}\t{}\t{} args\t{}\tpermission: {}",
                    b.id(),
                    n,
                    b.arity(),
                    description,
                    sig.permission
                );
            }
            continue;
        }
        if json {
            native.push(format!(
                "{{\"id\":{},\"name\":{:?},\"arity\":{},\"description\":{:?},\"category\":{:?}}}",
                b.id(),
                n,
                b.arity(),
                description,
                category
            ));
        } else {
            println!(
                "{}\t{}\t{} args\t{}\t{}",
                b.id(),
                n,
                b.arity(),
                description,
                category
            );
        }
    }
    let mut exports = Vec::new();
    for m in library::MODULES {
        if module
            .is_some_and(|filter| filter != m.name && m.name.strip_prefix("std/") != Some(filter))
        {
            continue;
        }
        for f in library::functions(m).map_err(model_error)? {
            let desc = library::description(m, &f);
            if inspect.is_some_and(|q| !q.eq_ignore_ascii_case(&f.name))
                || !matches(&format!("{} {} {}", f.name, desc, m.name))
            {
                continue;
            }
            matched += 1;
            let parameters = f
                .params
                .iter()
                .map(|p| format!("{{\"name\":{:?},\"type\":{:?}}}", p.name, p.ty.to_string()))
                .collect::<Vec<_>>()
                .join(",");
            if json {
                exports.push(format!("{{\"module\":{:?},\"version\":{},\"name\":{:?},\"arity\":{},\"description\":{:?},\"parameters\":[{}],\"returns\":{:?}}}", m.name, m.version, f.name, f.params.len(), desc, parameters, f.returns.to_string()));
            } else {
                println!("{}\t{}\t{} args\t{}", m.name, f.name, f.params.len(), desc);
            }
        }
    }
    if inspect.is_some() && matched == 0 {
        return Err("catalog operation not found".into());
    }
    if json {
        println!(
            "{{\"model\":\"A1\",\"patch\":\"P1\",\"operations\":[{}],\"library_operations\":[{}],\"host_operations\":[{}]}}",
            native.join(","),
            exports.join(","),
            hosts.join(",")
        );
    }
    Ok(())
}
struct RunOptions {
    inputs: Vec<String>,
    limits: core::Limits,
    show_return: bool,
    host_policy: Option<PathBuf>,
}
fn execute_program(
    program: &core::ir::Program,
    options: &RunOptions,
) -> Result<core::Execution, alpha_lang::Diagnostic> {
    if let Some(path) = &options.host_policy {
        #[cfg(feature = "host")]
        {
            let mut host = alpha_lang::host_runtime::HostRuntime::load(path)
                .map_err(|message| alpha_lang::Diagnostic::new(1, message))?;
            return core::execute_with_host(program, &options.inputs, options.limits, &mut host);
        }
        #[cfg(not(feature = "host"))]
        {
            let _ = path;
            return Err(alpha_lang::Diagnostic::new(
                1,
                "host adapter unavailable; rebuild with --features host",
            ));
        }
    }
    core::execute(program, &options.inputs, options.limits)
}
fn run_options(options: &[&str]) -> CliResult<RunOptions> {
    let mut inputs = Vec::new();
    let mut limits = core::Limits::default();
    let mut show_return = false;
    let mut host_policy = None;
    let mut i = 0;
    while i < options.len() {
        match options[i] {
            "--input" => {
                i += 1;
                inputs.push(
                    options
                        .get(i)
                        .ok_or("--input requires a value")?
                        .to_string(),
                );
            }
            "--max-steps" => {
                i += 1;
                limits.max_steps = options
                    .get(i)
                    .ok_or("--max-steps requires a positive integer")?
                    .parse()?;
                if limits.max_steps == 0 {
                    return Err("--max-steps must be positive".into());
                }
            }
            "--host-policy" if host_policy.is_none() => {
                i += 1;
                host_policy = Some(PathBuf::from(
                    options.get(i).ok_or("--host-policy requires a path")?,
                ));
            }
            "--max-host-calls" => {
                i += 1;
                limits.max_host_calls = options
                    .get(i)
                    .ok_or("--max-host-calls requires an integer from 0 to 32")?
                    .parse()?;
                if limits.max_host_calls > 32 {
                    return Err("--max-host-calls cannot exceed 32".into());
                }
            }
            "--show-return" => show_return = true,
            _ => return Err(format!("unknown run option {}", options[i]).into()),
        }
        i += 1;
    }
    Ok(RunOptions {
        inputs,
        limits,
        show_return,
        host_policy,
    })
}
#[cfg(feature = "browser")]
fn run_app(args: &[&str]) -> CliResult {
    let load = |format: &str, input: &str| -> CliResult<core::ir::Program> {
        Ok(match format {
            "core" => core::compile(&read_source(input)?)?,
            "model" => {
                core::model::Document::from_compact(&bounded::text_file(input)?)?.compile()?
            }
            "portable" => core::bytecode::decode(&bounded::file(
                input,
                bounded::PORTABLE_LIMIT,
                "portable input",
            )?)?,
            _ => return Err("app format must be core, model or portable".into()),
        })
    };
    match args {
        ["audit",format,input]=>println!("{}",alpha_lang::app::audit::audit(load(format,input)?)?),
        ["check", format, input] => {
            alpha_lang::app::App::new(load(format, input)?)?;
            println!("Valid interactive Alpha application");
        }
        ["build", format, input, wasm, output, options @ ..] => {
            let mut storage=false;let mut api=None;let mut platform=None;let mut ssr=false;let mut i=0;
            while i<options.len(){match options[i]{
                "--storage" if !storage=>storage=true,
                "--ssr" if !ssr=>ssr=true,
                "--platform" if platform.is_none()=>{i+=1;platform=Some(alpha_lang::app::platform::PlatformPolicy::load(Path::new(options.get(i).ok_or("platform policy path required")?))?);},
                "--api" if api.is_none()=>{i+=1;api=Some(alpha_lang::app::api::ApiPolicy::load(Path::new(options.get(i).ok_or("API policy path required")?))?);},
                _=>return Err("unknown or repeated app build option".into()),
            }i+=1;}
            let html=alpha_lang::app::bundle::build_options(load(format,input)?,&bounded::file(wasm, bounded::WASM_LIMIT, "Wasm input")?,storage,&api.unwrap_or_default(),ssr,&platform.unwrap_or_default())?;
            fs::write(output, html)?;
            println!("Built interactive Alpha application: {output}");
        }
        ["pwa",format,input,wasm,output,options @ ..] => {
            let storage=match options {[]=>false,["--storage"]=>true,_=>return Err("unknown PWA option".into())};
            alpha_lang::app::pwa::export(load(format,input)?,&bounded::file(wasm, bounded::WASM_LIMIT, "Wasm input")?,storage,&Default::default(),Path::new(output))?;
        }
        [kind @ ("desktop"|"mobile"),format,input,wasm,output,policy] => {
            let policy=alpha_lang::app::platform::PlatformPolicy::load(Path::new(policy))?;
            alpha_lang::app::platform::export(kind,load(format,input)?,&bounded::file(wasm, bounded::WASM_LIMIT, "Wasm input")?,&policy,Path::new(output))?;
        }
        _ => {
            return Err(
                "use alpha app check FORMAT INPUT | app build FORMAT INPUT WASM OUTPUT [--storage] [--api POLICY] [--ssr] [--platform POLICY] | app pwa FORMAT INPUT WASM DIR [--storage] | app desktop|mobile FORMAT INPUT WASM DIR POLICY"
                    .into(),
            )
        }
    }
    Ok(())
}
#[cfg(not(feature = "browser"))]
fn run_app(_: &[&str]) -> CliResult {
    Err("interactive apps require --features browser".into())
}
#[cfg(feature = "server")]
fn run_server(args: &[&str]) -> CliResult {
    let load = |format: &str, input: &str| -> CliResult<core::ir::Program> {
        Ok(match format {
            "core" => core::compile(&read_source(input)?)?,
            "model" => {
                core::model::Document::from_compact(&bounded::text_file(input)?)?.compile()?
            }
            "portable" => core::bytecode::decode(&bounded::file(
                input,
                bounded::PORTABLE_LIMIT,
                "portable input",
            )?)?,
            _ => return Err("server format must be core, model or portable".into()),
        })
    };
    match args {
        ["hash-password"]=>{
            use std::io::Read;
            let mut password=String::new();
            std::io::stdin().take(259).read_to_string(&mut password)?;
            if password.len()>258{return Err("password input exceeds one 256-byte line".into());}
            let password=password.strip_suffix("\r\n").or_else(||password.strip_suffix('\n')).unwrap_or(&password);
            if password.contains(['\r','\n']){return Err("password input must be one line".into());}
            println!("{}",alpha_lang::server::password_hash(password)?);
        }
        ["check",format,input,config]=>{alpha_lang::server::Server::load(load(format,input)?,Path::new(config))?;println!("Valid Alpha server");}
        ["serve",format,input,config,bind]=>{
            let server=alpha_lang::server::Server::load(load(format,input)?,Path::new(config))?;
            let bind=bind.parse()?;
            tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(server.serve(bind))?;
        }
        _=>return Err("use alpha server check FORMAT INPUT CONFIG | server serve FORMAT INPUT CONFIG 127.0.0.1:PORT".into())
    }
    Ok(())
}
#[cfg(not(feature = "server"))]
fn run_server(_: &[&str]) -> CliResult {
    Err("server requires --features server".into())
}
fn run_modules(args: &[&str]) -> CliResult {
    use alpha_lang::modules;
    match args {
        ["list"]=>println!("{}",serde_json::to_string_pretty(&modules::list(None)?)?),
        ["search",query]=>println!("{}",serde_json::to_string_pretty(&modules::list(Some(query))?)?),
        ["inspect",id]=>println!("{}",serde_json::to_string_pretty(&modules::inspect(id)?)?),
        ["source",id]=>print!("{}",modules::source(id)?),
        ["check"]=>println!("{}",modules::check()?),
        ["compose",manifest,out]=>modules::write_new(Path::new(out),&modules::compose(&modules::read_json(Path::new(manifest))?)?)?,
        ["create",id,out,options @ ..]=>{
            let(mut cfg,mut title,mut theme,mut app)=(serde_json::json!({}),None,"light",false);
            let mut rest=options;
            while !rest.is_empty(){
                match rest {
                    ["--config",file,tail @ ..]=>{cfg=modules::read_json(Path::new(file))?;rest=tail;}
                    ["--title",value,tail @ ..]=>{title=Some(*value);rest=tail;}
                    ["--theme",value,tail @ ..]=>{theme=value;rest=tail;}
                    ["--app",tail @ ..]=>{app=true;rest=tail;}
                    _=>return Err("unknown module option".into()),
                }
            }
            modules::create(id,Path::new(out),&cfg,title,theme,app)?;
            println!("Created Alpha module: {out}");
        }
        _=>return Err("use alpha module list|search QUERY|inspect ID|source ID|check|create ID OUTPUT [--config JSON --title TITLE --theme light|dark --app]|compose MANIFEST OUTPUT".into())
    }
    Ok(())
}
fn run() -> CliResult {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice(){
        [command @ ("run" | "execute"),input,options @ ..]=>{
            let options=run_options(options)?;
            let program=if *command=="execute"{core::bytecode::decode(&bounded::file(input, bounded::PORTABLE_LIMIT, "portable input")?)?}
                else{core::compile(&read_source(input)?)?};
            let result=execute_program(&program,&options)?;
            print!("{}",result.output);
            if options.show_return{println!("Return: {}",result.return_value);}
        }
        ["profile",input,options @ ..]=>{
            let options=run_options(options)?;
            if options.host_policy.is_some(){return Err("profiling uses hostless execution".into());}
            println!("{}",alpha_lang::performance::profile(&core::compile(&read_source(input)?)?,&options.inputs,options.limits)?);
        }
        ["parallel",source,function,arguments,workers]=>{
            println!("{}",alpha_lang::performance::parallel_json(&core::compile(&read_source(source)?)?,function,&read_source(arguments)?,workers.parse()?)?);
        }
        ["embedded",source,fixture]=>{
            let readings:Vec<i64>=serde_json::from_str(&read_source(fixture)?)?;
            println!("{}",alpha_lang::performance::embedded_sim(&core::compile(&read_source(source)?)?,&readings)?);
        }
        ["native-export",source,output]=>{
            alpha_lang::performance::native_export(&core::compile(&read_source(source)?)?,Path::new(output))?;
        }
        ["wasm-export",source,wasm,output]=>{
            alpha_lang::performance::wasm_export(&core::compile(&read_source(source)?)?,&bounded::file(wasm, bounded::WASM_LIMIT, "Wasm input")?,Path::new(output))?;
        }
        ["preview",source,wasm,bind]=>{
            #[cfg(all(feature="browser",feature="server"))]
            {tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(alpha_lang::app::preview::serve(Path::new(source),Path::new(wasm),bind.parse()?))?;}
            #[cfg(not(all(feature="browser",feature="server")))]
            {let _=(source,wasm,bind);return Err("preview requires --features browser,server".into());}
        }
        ["export",format,input,output]=>{
            let bytes=match *format{
                "core"=>core::bytecode::encode(&core::compile(&read_source(input)?)?)?,
                "model"=>core::bytecode::encode(&core::model::Document::from_compact(&bounded::text_file(input)?)?.compile()?)?,
                "project"=>core::bytecode::encode(&alpha_lang::project::Project::open(Path::new(input))?.compile()?)?,
                "web"=>compile(&read_source(input)?)?.into_bytes(),
                _=>return Err("export format must be core, model, project or web".into()),
            };
            alpha_lang::package::write_new(Path::new(output),&bytes)?;
            println!("{}",serde_json::json!({"bytes":bytes.len(),"sha256":alpha_lang::package::sha256(&bytes),"output":output}));
        }
        ["format",input,output]=>{let s=alpha_lang::ide::format_source(&read_source(input)?)?;alpha_lang::package::write_new(Path::new(output),s.as_bytes())?;println!("Canonical source saved (original unchanged)");}
        ["ide","symbols",input]=>println!("{}",serde_json::json!(alpha_lang::ide::symbols(&read_source(input)?)?)),
        ["ide","complete",input,prefix]=>println!("{}",alpha_lang::ide::complete(&read_source(input)?,prefix)?),
        ["ide","definition",input,name]=>println!("{}",alpha_lang::ide::definition(&read_source(input)?,name)?),
        ["ide","lint",input]=>println!("{}",alpha_lang::ide::lint(&read_source(input)?)?),
        ["benchmark",manifest]=>println!("{}",alpha_lang::benchmark::run(Path::new(manifest))?),
        ["repl"]=>alpha_lang::repl::run(std::io::stdin().lock(),std::io::stdout().lock())?,
        ["package",args @ ..]=>{
            use alpha_lang::package::{self,Package};
            match args {
                ["pack",name,version,manifest,output]=>{let bytes=Package::pack(Path::new(manifest),name,version)?;let info=Package::open(&bytes)?.info(&bytes);package::write_new(Path::new(output),&bytes)?;println!("{}",info);}
                ["inspect",input]=>{let bytes=package::read(Path::new(input))?;println!("{}",Package::open(&bytes)?.info(&bytes));}
                ["verify",input,pin]=>{let bytes=package::read(Path::new(input))?;println!("{}",Package::verify(&bytes,pin)?.info(&bytes));}
                ["install",input,pin,directory]=>{let bytes=package::read(Path::new(input))?;let p=Package::verify(&bytes,pin)?;p.install(Path::new(directory))?;println!("Installed pinned package {}",p.name);}
                _=>return Err("use alpha package pack NAME VERSION MANIFEST OUTPUT | inspect FILE | verify FILE SHA256 | install FILE SHA256 DIRECTORY".into())
            }
        },
        ["project",action,manifest,rest @ ..]=>{
            let project=alpha_lang::project::Project::open(Path::new(manifest))?;
            match (*action,rest) {
                ("lock",[])=>{project.create_lock()?;println!("Created project lock");}
                ("check",[])=>{project.check()?;println!("Valid locked Alpha project");}
                ("test",[])=>{let tests=project.test()?;for (path,_) in &tests {println!("PASS {path}");}println!("{} project tests passed",tests.len());}
                ("build",[output])=>{fs::write(output,core::bytecode::encode(&project.compile()?)?)?;}
                ("model",[output])=>{fs::write(output,project.document()?.compact())?;}
                ("run",options)=>{let opts=run_options(options)?;let result=execute_program(&project.compile()?,&opts)?;print!("{}",result.output);if opts.show_return{println!("Return: {}",result.return_value);}}
                _=>return Err("use alpha project lock|check|test|build|model|run MANIFEST [OUTPUT|OPTIONS]".into()),
            }
        },
        ["model",options @ ..]=>run_model(options)?,
        ["ai",options @ ..]=>alpha_lang::ai_cli::run(options)?,
        ["app",options @ ..]=>run_app(options)?,
        ["server",options @ ..]=>run_server(options)?,
        ["module",options @ ..]=>run_modules(options)?,
        ["prompt","check",input]=>{alpha_lang::prompt::emit::compile(&read_source(input)?)?;println!("Valid deterministic Alpha prompt");},
        ["prompt","compile",input,output]=>{let code=alpha_lang::prompt::emit::source(&read_source(input)?)?;alpha_lang::modules::write_new(Path::new(output),&code)?;println!("Generated real Alpha source: {output}");},
        ["prompt","build",input,wasm,output]=>{
            #[cfg(feature="browser")]
            {let p=alpha_lang::prompt::emit::compile(&read_source(input)?)?;
             let html=alpha_lang::app::bundle::build(p,&bounded::file(wasm,bounded::WASM_LIMIT,"Wasm input")?,false)?;
             alpha_lang::package::write_new(Path::new(output),html.as_bytes())?;println!("Built hostless Alpha application: {output}");}
            #[cfg(not(feature="browser"))]
            {let _=(input,wasm,output);return Err("prompt build requires --features browser".into());}
        },
        ["database","queue-init",policy,alias]=>{
            #[cfg(feature="host")]
            {let host=alpha_lang::host_runtime::HostRuntime::load(Path::new(policy))?;host.init_queue(alias)?;println!("Queue initialized");}
            #[cfg(not(feature="host"))]
            {let _=(policy,alias);return Err("database queue-init requires --features host".into());}
        }
        ["database","migrate",policy,alias]=>{
            #[cfg(feature="host")]
            {let host=alpha_lang::host_runtime::HostRuntime::load(Path::new(policy))?;println!("{}",if host.migrate(alias)?{"Migration applied"}else{"Migration already applied"});}
            #[cfg(not(feature="host"))]
            {let _=(policy,alias);return Err("database migrate requires --features host".into());}
        }

        ["build",input,output]=>{
            let program=core::compile(&read_source(input)?)?;
            let bytes=core::bytecode::encode(&program)?;
            fs::write(output,&bytes)?;
            println!("Compiled {input} → {output} ({} bytes, Core IR v{})",bytes.len(),program.version());
        }
        ["verify",input]=>{
            let program=core::bytecode::decode(&bounded::file(input, bounded::PORTABLE_LIMIT, "portable input")?)?;
            println!("Verified Alpha Core IR v{}: {}",program.version(),program.name());
        }
        ["encode",word]=>println!("{}",WordId::encode(word)?.bits()),
        ["decode",bits]=>println!("{}",WordId::from_bits(bits)?.decode()),
        ["keywords"]=>{for &k in Keyword::ALL{println!("{}\t{}\t{}",k.spelling(),WordId::encode(k.spelling())?.bits(),k.category());}}
        ["check",input]=>{
            let source=read_source(input)?;
            if is_web(&source){let p=parse(&source)?;println!("Valid Alpha Web: {} pages, {} components",p.pages.len(),p.components.len());}
            else{let p=core::compile(&source)?;println!("Valid Alpha Core IR v{}: {} functions, {} main instructions",p.version(),p.functions().len(),p.main().instructions().len());}
        }
        ["ir",input]=>{
            let bytes=bounded::file(input, bounded::PORTABLE_LIMIT, "portable input")?;
            if bytes.starts_with(core::bytecode::MAGIC){println!("{:#?}",core::bytecode::decode(&bytes)?);}
            else{
                if bytes.len()>bounded::TEXT_LIMIT{return Err("text input exceeds 1048576 byte input limit".into());}
                let source=std::str::from_utf8(&bytes)?;
                if is_web(source){println!("{:#?}",parse(source)?);}else{println!("{:#?}",core::compile(source)?);}
            }
        }
        ["compile",input,output]=>{
            let html=compile(&read_source(input)?)?;
            fs::write(output,html)?;
            println!("Compiled {input} → {output}");
        }
        ["dictionary","build",dir,output]=>{
            let v=Vocabulary::from_directory(Path::new(dir))?;
            let mut writer=BufWriter::new(fs::File::create(output)?);v.write(&mut writer)?;writer.flush()?;
            println!("Indexed {} unique words into {output}",v.len());
        }
        ["dictionary","verify",file]=>{
            let v=Vocabulary::read(BufReader::new(fs::File::open(file)?))?;
            for id in v.identities(){if WordId::encode(&id.decode())?!=*id{return Err("round-trip mismatch".into());}}
            println!("Verified {} unique binary identities; zero duplicates",v.len());
        }
        ["dictionary","lookup",file,word]=>{
            let id=WordId::encode(word)?;
            let v=Vocabulary::read(BufReader::new(fs::File::open(file)?))?;
            println!("{}: {}\nVocabulary: {}\nSemantic category: {}",id.decode(),id.bits(),if v.contains(word){"present"}else{"not present"},lookup_word(word).map_or("not executable",Keyword::category));
        }
        []|["help"]|["--help"]=>println!("Alpha {}\n  Use - for UTF-8 source from stdin with run, check, build, compile or model import.\n  alpha run INPUT [--input VALUE] [--max-steps N] [--show-return] [--host-policy FILE] [--max-host-calls N]\n  alpha build INPUT COMPILED_OUTPUT\n  alpha execute COMPILED_INPUT [--input VALUE] [--max-steps N] [--show-return] [--host-policy FILE] [--max-host-calls N]\n  alpha verify COMPILED_INPUT\n  alpha check INPUT\n  alpha ir INPUT\n  alpha compile WEB_INPUT HTML_OUTPUT\n  alpha encode WORD\n  alpha decode BITS\n  alpha keywords\n  alpha dictionary build DIRECTORY OUTPUT\n  alpha dictionary verify FILE\n  alpha dictionary lookup FILE WORD\n  alpha project lock|check|test|run MANIFEST [OPTIONS]\n  alpha project build|model MANIFEST OUTPUT\n  alpha model import SOURCE MODEL\n  alpha model render MODEL SOURCE\n  alpha model view MODEL\n  alpha model run MODEL [--input VALUE] [--max-steps N] [--show-return] [--host-policy FILE] [--max-host-calls N]\n  alpha model build MODEL COMPILED_OUTPUT\n  alpha model check MODEL\n  alpha model fingerprint MODEL\n  alpha model patch MODEL PATCH OUTPUT\n  alpha model catalog [--json] [--search QUERY | --inspect NAME_OR_ID] [--module NAME]\n  alpha app check FORMAT INPUT | app build FORMAT INPUT WASM OUTPUT [--storage] [--api POLICY] [--ssr] [--platform POLICY] | app pwa FORMAT INPUT WASM DIR [--storage] | app desktop|mobile FORMAT INPUT WASM DIR POLICY\n  alpha package pack NAME VERSION MANIFEST OUTPUT\n  alpha package inspect|verify|install FILE [SHA256 [DIRECTORY]]\n  alpha format SOURCE OUTPUT\n  alpha ide symbols|lint SOURCE\n  alpha ide complete|definition SOURCE NAME\n  alpha repl\n  alpha benchmark MANIFEST\n  alpha profile SOURCE [--input VALUE]\n  alpha parallel SOURCE FUNCTION JOBS_JSON WORKERS\n  alpha embedded SOURCE TEMPERATURES_JSON\n  alpha wasm-export SOURCE WASM NEW_DIRECTORY\n  alpha native-export SOURCE NEW_DIRECTORY\n  alpha preview SOURCE WASM LOOPBACK_BIND\n  alpha export FORMAT INPUT OUTPUT\n  alpha app audit FORMAT INPUT\n  alpha server check FORMAT INPUT CONFIG\n  alpha server serve FORMAT INPUT CONFIG BIND\n  alpha database migrate|queue-init POLICY ALIAS\n  alpha prompt check INPUT | prompt compile INPUT OUTPUT | prompt build INPUT WASM HTML_OUTPUT\n  alpha module list|search QUERY|inspect ID|create ID OUTPUT|compose MANIFEST OUTPUT|check\n  alpha ai guide | browse [ADDRESS] | search QUERY | inspect ADDRESS | validate FORMAT FILE | patch MODEL PATCH OUTPUT",env!("CARGO_PKG_VERSION")),
        ["--version"]=>println!("Alpha {}",env!("CARGO_PKG_VERSION")),
        _=>return Err("invalid arguments; run alpha --help".into()),
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
