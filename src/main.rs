use alpha_lang::{
    compile, core,
    encoding::WordId,
    parse,
    semantics::{lookup_word, Keyword},
    vocabulary::Vocabulary,
};
use std::{
    env, fs,
    io::{BufReader, BufWriter, Write},
    path::Path,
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
    if path == "-" {
        std::io::read_to_string(std::io::stdin().lock())
    } else {
        fs::read_to_string(path)
    }
}

fn run_model(args: &[&str]) -> CliResult {
    use core::model::{Document, CATALOG};
    let load = |path: &str| -> CliResult<Document> {
        Document::from_compact(&fs::read_to_string(path)?).map_err(model_error)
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
                .patch(&fs::read_to_string(patch)?)
                .map_err(model_error)?;
            fs::write(output, doc.compact())?;
        }
        ["run", input, options @ ..] => {
            let program = load(input)?.compile().map_err(model_error)?;
            let (inputs, limits, show_return) = run_options(options)?;
            let result = core::execute(&program, &inputs, limits).map_err(model_error)?;
            print!("{}", result.output);
            if show_return {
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
        ["catalog"] => {
            for (b, n, description) in CATALOG {
                println!("{}\t{}\t{} args\t{}", b.id(), n, b.arity(), description);
            }
        }
        ["catalog", "--json"] => {
            print!("{{\"model\":\"A1\",\"patch\":\"P1\",\"operations\":[");
            for (i, (b, n, description)) in CATALOG.iter().enumerate() {
                if i > 0 {
                    print!(",");
                }
                // Catalog descriptions are controlled printable ASCII (covered by a catalog test).
                print!(
                    "{{\"id\":{},\"name\":{:?},\"arity\":{},\"description\":{:?}}}",
                    b.id(),
                    n,
                    b.arity(),
                    description
                );
            }
            println!("]}}");
        }
        _ => {
            return Err(
                "use alpha model import|render|view|check|fingerprint|patch|run|build|catalog"
                    .into(),
            )
        }
    }
    Ok(())
}
fn run_options(options: &[&str]) -> CliResult<(Vec<String>, core::Limits, bool)> {
    let mut inputs = Vec::new();
    let mut limits = core::Limits::default();
    let mut show_return = false;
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
            "--show-return" => show_return = true,
            _ => return Err(format!("unknown run option {}", options[i]).into()),
        }
        i += 1;
    }
    Ok((inputs, limits, show_return))
}
fn run() -> CliResult {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice(){
        [command @ ("run" | "execute"),input,options @ ..]=>{
            let (inputs,limits,show_return)=run_options(options)?;
            let program=if *command=="execute"{core::bytecode::decode(&fs::read(input)?)?}
                else{core::compile(&read_source(input)?)?};
            let result=core::execute(&program,&inputs,limits)?;
            print!("{}",result.output);
            if show_return{println!("Return: {}",result.return_value);}
        }
        ["model",options @ ..]=>run_model(options)?,
        ["build",input,output]=>{
            let program=core::compile(&read_source(input)?)?;
            let bytes=core::bytecode::encode(&program)?;
            fs::write(output,&bytes)?;
            println!("Compiled {input} → {output} ({} bytes, Core IR v{})",bytes.len(),program.version());
        }
        ["verify",input]=>{
            let program=core::bytecode::decode(&fs::read(input)?)?;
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
            let bytes=fs::read(input)?;
            if bytes.starts_with(core::bytecode::MAGIC){println!("{:#?}",core::bytecode::decode(&bytes)?);}
            else{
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
        []|["help"]|["--help"]=>println!("Alpha {}\n  Use - for UTF-8 source from stdin with run, check, build, compile or model import.\n  alpha run INPUT [--input VALUE] [--max-steps N] [--show-return]\n  alpha build INPUT COMPILED_OUTPUT\n  alpha execute COMPILED_INPUT [--input VALUE] [--max-steps N] [--show-return]\n  alpha verify COMPILED_INPUT\n  alpha check INPUT\n  alpha ir INPUT\n  alpha compile WEB_INPUT HTML_OUTPUT\n  alpha encode WORD\n  alpha decode BITS\n  alpha keywords\n  alpha dictionary build DIRECTORY OUTPUT\n  alpha dictionary verify FILE\n  alpha dictionary lookup FILE WORD\n  alpha model import SOURCE MODEL\n  alpha model render MODEL SOURCE\n  alpha model view MODEL\n  alpha model run MODEL [--input VALUE] [--max-steps N] [--show-return]\n  alpha model build MODEL COMPILED_OUTPUT\n  alpha model check MODEL\n  alpha model fingerprint MODEL\n  alpha model patch MODEL PATCH OUTPUT\n  alpha model catalog [--json]",env!("CARGO_PKG_VERSION")),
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
