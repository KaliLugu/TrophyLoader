use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    time::Duration,
};

use sha2::{Digest, Sha256};
use ureq::ResponseExt;

const MAX_SIZE: u64 = 20 << 20;

fn agent(seconds: u64) -> ureq::Agent {
    let timeout = Some(Duration::from_secs(seconds));
    ureq::Agent::config_builder().timeout_global(timeout).build().into()
}

pub fn download(url: &str) -> Result<Vec<u8>, ureq::Error> {
    agent(15).get(url).call()?.body_mut().with_config().limit(MAX_SIZE).read_to_vec()
}

/// Pour les gros fichiers : écrit au fur et à mesure, et annonce les octets reçus.
/// S'arrête après `size` octets. Renvoie la taille et le SHA-256 de ce qui est écrit.
pub fn download_to(
    url: &str,
    path: &Path,
    size: u64,
    progress: impl Fn(u64),
) -> Result<(u64, String), ureq::Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(3600)))
        .build()
        .into();
    let mut response = agent.get(url).call()?;
    // Un octet de plus, pour voir qu'un fichier est plus gros que prévu.
    let mut body = response.body_mut().as_reader().take(size + 1);
    let mut file = File::create(path)?;
    let mut buffer = vec![0; 64 << 10];
    let (mut done, mut hash) = (0, Sha256::new());
    loop {
        let n = match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        file.write_all(&buffer[..n])?;
        hash.update(&buffer[..n]);
        done += n as u64;
        progress(done);
    }
    Ok((done, hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()))
}

/// Un fichier distant dont on ne télécharge que les morceaux lus.
pub struct RemoteFile {
    agent: ureq::Agent,
    /// Après la première lecture, l'adresse finale : GitHub redirige à chaque fois.
    url: String,
    size: u64,
    position: u64,
    blocks: HashMap<u64, Vec<u8>>,
}

const BLOCK: u64 = 128 << 10;
/// Au-delà, ce n'est plus un aperçu.
const MAX_BLOCKS: usize = 64;

impl RemoteFile {
    pub fn new(url: &str, size: u64) -> Self {
        let blocks = HashMap::new();
        Self { agent: agent(30), url: url.to_owned(), size, position: 0, blocks }
    }

    fn fetch(&mut self, block: u64) -> io::Result<Vec<u8>> {
        if self.blocks.len() >= MAX_BLOCKS {
            return Err(io::Error::other("too many requests"));
        }
        let start = block * BLOCK;
        let length = BLOCK.min(self.size - start);
        let range = format!("bytes={start}-{}", start + length - 1);
        let get = self.agent.get(&self.url).header("Range", range);
        let mut response = get.call().map_err(io::Error::other)?;
        if response.status() != 206 {
            return Err(io::Error::other(response.status().to_string()));
        }
        self.url = response.get_uri().to_string();
        let mut bytes = Vec::new();
        response.body_mut().as_reader().take(length).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != length {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(bytes)
    }
}

impl Read for RemoteFile {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.position >= self.size || out.is_empty() {
            return Ok(0);
        }
        let block = self.position / BLOCK;
        if !self.blocks.contains_key(&block) {
            let bytes = self.fetch(block)?;
            self.blocks.insert(block, bytes);
        }
        let n = (&self.blocks[&block][(self.position % BLOCK) as usize..]).read(out)?;
        self.position += n as u64;
        Ok(n)
    }
}

impl Seek for RemoteFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let position = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.size.checked_add_signed(n),
            SeekFrom::Current(n) => self.position.checked_add_signed(n),
        };
        self.position = position.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}
