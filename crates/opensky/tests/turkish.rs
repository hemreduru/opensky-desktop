//! Evaluates transcripts, not intent inference. Only feed synthetic fixtures.
use opensky::{Permit, speech};
fn clean(s: &str) -> String {
    s.replace('I', "ı")
        .replace('İ', "i")
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
#[tokio::test]
#[ignore = "uses the local multilingual Whisper model and synthetic WAV fixtures"]
async fn turkish_speech() {
    let path = std::path::PathBuf::from(std::env::var_os("OPENSKY_TEST_AUDIO").unwrap());
    let mut matched = 0;
    for (i, text) in include_str!("../../../scripts/turkish.txt")
        .lines()
        .enumerate()
    {
        let wav = std::fs::read(path.join(format!("{i}.wav"))).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16000);
        let offset = wav.windows(4).position(|s| s == b"data").unwrap() + 8;
        let samples = wav[offset..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect::<Vec<_>>();
        let (tx, rx) = tokio::sync::mpsc::channel(2);
        tx.send(samples).await.unwrap();
        drop(tx);
        let at = std::time::Instant::now();
        let actual = speech::local(rx, "tr", Permit::default()).await.unwrap();
        let ok = clean(&actual) == clean(text);
        matched += usize::from(ok);
        println!(
            "{} matched={} time={:?} transcript={}",
            i + 1,
            ok,
            at.elapsed(),
            actual
        );
    }
    println!("{matched} of 20 exact normalized transcripts");
    assert!(matched >= 18);
}
