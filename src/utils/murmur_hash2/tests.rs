use crate::utils::murmur_hash2::murmur_hash2;

#[test]
fn test() {
    assert_eq!(murmur_hash2(b"", 0), 0x00000000);
    assert_eq!(murmur_hash2(b"a", 0), 0x92685f5e);
    assert_eq!(murmur_hash2(b"ab", 0), 0x1aa14063);
    assert_eq!(murmur_hash2(b"abc", 0), 0x13577c9b);
    assert_eq!(murmur_hash2(b"abcd", 0), 0x26873021);
    assert_eq!(murmur_hash2(b"abcde", 0), 0x5f09a8de);
    assert_eq!(murmur_hash2(b"abcdefgh", 0), 0x042287e6);
    assert_eq!(murmur_hash2(b"drm", 0), 0x16664179);
    assert_eq!(murmur_hash2(b"input", 0), 0xc1a28470);
    assert_eq!(murmur_hash2(b"drm", 1), 0x2f76b98c);
}
