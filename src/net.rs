use std::time::Duration;

const MAX_SIZE: u64 = 20 << 20;

pub fn download(url: &str) -> Result<Vec<u8>, ureq::Error> {
    let agent: ureq::Agent =
        ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().into();
    agent.get(url).call()?.body_mut().with_config().limit(MAX_SIZE).read_to_vec()
}
