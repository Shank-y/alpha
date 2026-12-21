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
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice(){
        [command @ ("run" | "execute"),input,options @ ..]=>{
            let mut inputs=Vec::new();let mut limits=core::Limits::default();let mut show_return=false;
            let mut i=0;
            while i<options.len(){
                match options[i]{
                    "--input"=>{i+=1;inputs.push(options.get(i).ok_or("--input requires a value")?.to_string());}
                    "--max-steps"=>{i+=1;limits.max_steps=options.get(i).ok_or("--max-steps requires a positive integer")?.parse()?;if limits.max_steps==0{return Err("--max-steps must be positive".into());}}
                    "--show-return"=>show_return=true,
                    _=>return Err(format!("unknown run option {}",options[i]).into()),
                }
                i+=1;
            }
            let program=if *command=="execute"{core::bytecode::decode(&fs::read(input)?)?}
                else{core::compile(&fs::read_to_string(input)?)?};
            let result=core::execute(&program,&inputs,limits)?;
            print!("{}",result.output);
            if show_return{println!("Return: {}",result.return_value);}
        }
        ["build",input,output]=>{
            let program=core::compile(&fs::read_to_string(input)?)?;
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
            let source=fs::read_to_string(input)?;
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
            let html=compile(&fs::read_to_string(input)?)?;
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
        []|["help"]|["--help"]=>println!("Alpha {}\n  alpha run INPUT [--input VALUE] [--max-steps N] [--show-return]\n  alpha build INPUT COMPILED_OUTPUT\n  alpha execute COMPILED_INPUT [--input VALUE] [--max-steps N] [--show-return]\n  alpha verify COMPILED_INPUT\n  alpha check INPUT\n  alpha ir INPUT\n  alpha compile WEB_INPUT HTML_OUTPUT\n  alpha encode WORD\n  alpha decode BITS\n  alpha keywords\n  alpha dictionary build DIRECTORY OUTPUT\n  alpha dictionary verify FILE\n  alpha dictionary lookup FILE WORD",env!("CARGO_PKG_VERSION")),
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
