use std::fs;
use std::path::Path;

#[test]
fn test_encode_hello() {
    let res = base32768::encode(&[72u8, 101u8, 108u8, 108u8, 111u8]);
    assert_eq!(res, "䩲腻㐿");
}

#[test]
fn test_decode_hello() {
    let hello = [72u8, 101u8, 108u8, 108u8, 111u8];
    let decoded = base32768::decode("䩲腻㐿").unwrap();
    assert_eq!(decoded.as_slice(), hello);
}

#[test]
fn run_encode_decode_test_suite() {
    let src_dir = Path::new(file!()).parent().unwrap().to_str().unwrap();
    for path in glob::glob(&format!("{}/test/**/*.bin", src_dir))
        .expect("Failed to glob test directory")
        .flatten()
    {
        let bin_vec = fs::read(&path).unwrap();
        let test_string = fs::read_to_string(path.with_extension("txt")).unwrap();

        let encoded = base32768::encode(&bin_vec);
        assert_eq!(
            encoded,
            test_string,
            "encode mismatch for {}",
            path.display()
        );

        let decoded = base32768::decode(&encoded).unwrap_or_else(|e| {
            panic!("decode error for {}: {e}", path.display());
        });
        assert_eq!(
            decoded.as_slice(),
            bin_vec.as_slice(),
            "decode mismatch for {}",
            path.display()
        );
    }
}
