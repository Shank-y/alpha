use alpha_lang::{
    compile,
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
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice(){
        ["encode",word]=>println!("{}",WordId::encode(word)?.bits()),
        ["decode",bits]=>println!("{}",WordId::from_bits(bits)?.decode()),
        ["keywords"]=>{for &k in Keyword::ALL{println!("{}\t{}\t{}",k.spelling(),WordId::encode(k.spelling())?.bits(),k.category());}}
        ["check",input]=>{let p=parse(&fs::read_to_string(input)?)?;println!("Valid Alpha: {} pages, {} components",p.pages.len(),p.components.len());}
        ["ir",input]=>println!("{:#?}",parse(&fs::read_to_string(input)?)?),
        ["compile",input,output]=>{let html=compile(&fs::read_to_string(input)?)?;fs::write(output,html)?;println!("Compiled {input} → {output}");}
        ["dictionary","build",dir,output]=>{
            let v=Vocabulary::from_directory(Path::new(dir))?;
            let mut writer=BufWriter::new(fs::File::create(output)?);v.write(&mut writer)?;writer.flush()?;
            println!("Indexed {} unique words into {output}",v.len());
        }
        ["dictionary","verify",file]=>{let v=Vocabulary::read(BufReader::new(fs::File::open(file)?))?;for id in v.identities(){if WordId::encode(&id.decode())?!=*id{return Err("round-trip mismatch".into());}}println!("Verified {} unique binary identities; zero duplicates",v.len());}
        ["dictionary","lookup",file,word]=>{
            let id=WordId::encode(word)?;
            let v=Vocabulary::read(BufReader::new(fs::File::open(file)?))?;
            println!("{}: {}\nVocabulary: {}\nSemantic category: {}",id.decode(),id.bits(),if v.contains(word){"present"}else{"not present"},lookup_word(word).map_or("not executable",Keyword::category));
        }
        []|["help"]|["--help"]=>println!("Alpha 0.1.0\n  alpha compile INPUT OUTPUT\n  alpha check INPUT\n  alpha ir INPUT\n  alpha encode WORD\n  alpha decode BITS\n  alpha keywords\n  alpha dictionary build DIRECTORY OUTPUT\n  alpha dictionary verify FILE\n  alpha dictionary lookup FILE WORD"),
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
