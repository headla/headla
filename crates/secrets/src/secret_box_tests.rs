//! The tests of [`SecretBox`]: sealing, opening, the rotation of a key and the change of the cipher.

use super::*;
use aes_gcm::Aes128Gcm;

const SECRET: &[u8] = b"0123456789abcdef0123456789abcdef";

fn sealed(b: &SecretBox, text: &str) -> String {
    b.seal(text).unwrap_or_default()
}

#[test]
fn sealed_text_opens_with_the_same_key_and_is_not_readable() {
    let b = SecretBox::new(SECRET, "smtp");
    let s = sealed(&b, "hunter2");
    assert!(s.starts_with("v2:") && !s.contains("hunter2"));
    assert!(s.starts_with(&format!("v2:{}:", b.current_id())));
    assert_eq!(SecretBox::newest_version(), "v2");
    assert_eq!(b.open(&s).as_deref(), Ok("hunter2"));
    assert_eq!(b.open(&sealed(&b, "")).as_deref(), Ok(""));
    assert_eq!(format!("{b:?}"), "SecretBox { .. }", "no key in a log");
}

#[test]
fn a_derived_key_differs_from_the_secret_and_from_the_key_of_another_purpose() {
    let a = derive_key(SECRET, "access-token");
    assert_ne!(a.as_slice(), SECRET, "the secret is not the key");
    assert_ne!(a, derive_key(SECRET, "smtp-password"));
    assert_eq!(
        a,
        derive_key(SECRET, "access-token"),
        "the same input gives the same key"
    );
    assert_ne!(
        a,
        derive_key(b"another secret, long enough!!", "access-token")
    );
}

#[test]
fn every_seal_is_different_so_equal_passwords_cannot_be_told() {
    let b = SecretBox::new(SECRET, "smtp");
    assert_ne!(sealed(&b, "same"), sealed(&b, "same"));
}

#[test]
fn another_secret_or_purpose_cannot_open_it_and_a_changed_byte_is_noticed() {
    let b = SecretBox::new(SECRET, "smtp");
    let s = sealed(&b, "pw");
    assert!(SecretBox::new(b"another secret, long enough!!", "smtp")
        .open(&s)
        .is_err());
    assert!(SecretBox::new(SECRET, "mail-jobs").open(&s).is_err());
    let mut broken = s.clone();
    let last = broken.pop().unwrap_or('0');
    broken.push(if last == '0' { '1' } else { '0' });
    assert!(b.open(&broken).is_err());
    for junk in [
        "",
        "v1:",
        "v1:zz",
        "v1:00",
        "v1:0",
        "v1:a\u{e9}0",
        "plain",
        "v2:0011",
    ] {
        assert!(b.open(junk).is_err(), "{junk}");
    }
}

const OLD: &[u8] = b"an older secret that was replaced";

/// What the box sealed before keys had ids.
fn v1(secret: &[u8], purpose: &str, plain: &str) -> String {
    let cipher = Aes256Gcm::new(&derive_key(secret, purpose).into());
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let sealed = cipher.encrypt(&nonce, plain.as_bytes()).unwrap_or_default();
    format!("v1:{}{}", hex(&nonce), hex(&sealed))
}

#[test]
fn data_sealed_with_the_old_key_opens_after_the_rotation_and_is_resealed_with_the_new_one() {
    let old_box = SecretBox::new(OLD, "totp-secret");
    let sealed_before = sealed(&old_box, "JBSWY3DPEHPK3PXP");
    let ring = Keyring::new(SECRET, &[OLD]);
    let now = SecretBox::with_keys(&ring, "totp-secret");
    assert_eq!(now.open(&sealed_before).as_deref(), Ok("JBSWY3DPEHPK3PXP"));
    assert!(!now.is_current(&sealed_before));
    let again = now.reseal(&sealed_before).unwrap_or_default();
    assert!(now.is_current(&again) && again != sealed_before);
    // Read with the new secret only: the old one is not needed any more.
    let only_new = SecretBox::new(SECRET, "totp-secret");
    assert_eq!(only_new.open(&again).as_deref(), Ok("JBSWY3DPEHPK3PXP"));
    assert!(
        only_new.open(&sealed_before).is_err(),
        "the old key is gone"
    );
    assert_eq!(
        now.reseal(&again).as_deref(),
        Ok(again.as_str()),
        "already current: unchanged"
    );
}

#[test]
fn data_without_a_key_id_opens_with_any_key_of_the_ring_and_a_missing_key_is_named() {
    let ring = Keyring::new(SECRET, &[OLD]);
    let now = SecretBox::with_keys(&ring, "smtp-password");
    let legacy_old = v1(OLD, "smtp-password", "pw-old");
    let legacy_new = v1(SECRET, "smtp-password", "pw-new");
    assert_eq!(now.open(&legacy_old).as_deref(), Ok("pw-old"));
    assert_eq!(now.open(&legacy_new).as_deref(), Ok("pw-new"));
    assert!(now.reseal(&legacy_old).is_ok_and(|s| s.starts_with("v2:")));
    let lost = SecretBox::new(OLD, "smtp-password")
        .seal("x")
        .unwrap_or_default();
    let why = SecretBox::new(SECRET, "smtp-password")
        .open(&lost)
        .unwrap_err()
        .to_string();
    assert!(
        why.contains(Key::new(OLD).id()) && why.contains("HEADLA_SECRET_PREVIOUS"),
        "{why}"
    );
    assert!(
        SecretBox::new(SECRET, "smtp-password")
            .reseal(&lost)
            .is_err(),
        "a rotation never loses data"
    );
}

/// Every listed version opens what was sealed when it was the newest. The values were made with OpenSSL (HKDF-SHA256 and
/// AES-256-GCM), not with this code, so a listed version that is changed instead of followed by a new one fails here. Closest test:
/// `data_without_a_key_id_opens_with_any_key_of_the_ring_and_a_missing_key_is_named`, which seals with the code it opens with.
#[test]
fn every_listed_version_opens_a_value_recorded_outside_of_this_code() {
    let recorded = [
        "v2:b6c46182:0c0d0e0f1011121314151617337f96782a3f1bf3d13c9eced59c024a4c97653121d238",
        "v1:000102030405060708090a0bd9e3e993f732a0cc0bed11d054d22ea561f154cb78f400",
    ];
    let b = SecretBox::new(SECRET, "smtp");
    let names: Vec<&str> = VERSIONS.iter().map(|v| v.name).collect();
    let of_recorded: Vec<&str> = recorded.iter().map(|r| &r[..2]).collect();
    assert_eq!(names, of_recorded, "a recorded value for each version");
    for value in recorded {
        assert_eq!(b.open(value).as_deref(), Ok("hunter2"), "{value}");
    }
}

/// A cipher that exists only here: AES-128-GCM with the nonce at the end, under a key of its own (another key length and another
/// layout than those of the listed versions).
const V3: Version = Version {
    name: "v3",
    names_key: true,
    derive: |secret, purpose| derive_key(secret, &format!("{purpose}-v3")),
    seal: |key, plain| {
        let nonce = Aes128Gcm::generate_nonce(&mut OsRng);
        let mut bytes = short(key)?.encrypt(&nonce, plain).ok()?;
        bytes.extend(nonce);
        Some(bytes)
    },
    open: |key, bytes| {
        let (body, nonce) = bytes.split_at_checked(bytes.len().checked_sub(NONCE_LEN)?)?;
        short(key)?.decrypt(Nonce::from_slice(nonce), body).ok()
    },
};

fn short(key: &[u8; 32]) -> Option<Aes128Gcm> {
    Aes128Gcm::new_from_slice(&key[..16]).ok()
}

/// The table of a later release: one new entry in front of those of today.
const LATER: &[Version] = &[V3, V2, V1];

/// Closest test: `data_sealed_with_the_old_key_opens_after_the_rotation_and_is_resealed_with_the_new_one`, which changes the key and
/// keeps the cipher; here the key stays and the cipher changes, through a table that only a test has.
#[test]
fn a_new_cipher_seals_beside_the_old_ones_and_the_rotation_moves_old_data_to_it() {
    let ring = Keyring::single(SECRET);
    let now = SecretBox::with_versions(&ring, "totp-secret", LATER);
    let new = sealed(&now, "JBSWY3DPEHPK3PXP");
    assert!(
        new.starts_with(&format!("v3:{}:", ring.current().id())),
        "{new}"
    );
    assert_eq!(now.open(&new).as_deref(), Ok("JBSWY3DPEHPK3PXP"));
    let before = [
        sealed(&SecretBox::new(SECRET, "totp-secret"), "JBSWY3DPEHPK3PXP"),
        v1(SECRET, "totp-secret", "JBSWY3DPEHPK3PXP"),
    ];
    for old in before {
        assert_eq!(now.open(&old).as_deref(), Ok("JBSWY3DPEHPK3PXP"), "{old}");
        assert!(!now.is_current(&old), "{old}");
        let again = now.reseal(&old).unwrap_or_default();
        assert!(again.starts_with("v3:") && now.is_current(&again), "{old}");
        assert_eq!(now.open(&again).as_deref(), Ok("JBSWY3DPEHPK3PXP"));
        assert_eq!(now.reseal(&again).as_deref(), Ok(again.as_str()));
    }
}

/// The key and the cipher change in one rotation: data of the old version under the old key is sealed again with both new.
#[test]
fn a_rotation_can_change_the_key_and_the_cipher_at_once() {
    let old = sealed(&SecretBox::new(OLD, "smtp-password"), "pw");
    let ring = Keyring::new(SECRET, &[OLD]);
    let now = SecretBox::with_versions(&ring, "smtp-password", LATER);
    let again = now.reseal(&old).unwrap_or_default();
    let only_new = Keyring::single(SECRET);
    let only_new = SecretBox::with_versions(&only_new, "smtp-password", LATER);
    assert_eq!(only_new.open(&again).as_deref(), Ok("pw"));
    assert!(only_new.open(&old).is_err(), "the old key is gone");
}

/// The version in front of a value decides how it is opened: no other version is tried, and a value that names no key is opened by
/// `v1` only.
#[test]
fn a_value_opens_only_as_the_version_and_with_the_key_it_names() {
    let ring = Keyring::single(SECRET);
    let later = SecretBox::with_versions(&ring, "smtp", LATER);
    let new = sealed(&later, "pw");
    let today = SecretBox::new(SECRET, "smtp");
    assert!(today.open(&new).is_err(), "a version that is not listed");
    let old = sealed(&today, "pw");
    let id = ring.current().id();
    for wrong in [
        new.replacen("v3", "v2", 1),
        old.replacen("v2", "v3", 1),
        old.replacen(&format!("{id}:"), "", 1),
        old.replacen("v2", "v1", 1),
        old.replacen("v2", "", 1),
        format!("v3:{id}:00"),
        format!("v2:{id}:00"),
        format!("v2:{id}:"),
    ] {
        assert!(later.open(&wrong).is_err(), "{wrong}");
    }
}
