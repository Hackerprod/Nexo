//! Schannel. `rt/nx_tls.h` explica cada paso.
use super::*;
use std::ptr::{null, null_mut};
use std::sync::Arc;

type Handle = [usize; 2];
#[repr(C)]
struct Buffer { size: u32, kind: u32, p: P }
#[repr(C)]
struct Buffers { version: u32, count: u32, all: *mut Buffer }
#[repr(C)]
struct Certificate { encoding: u32, der: *const u8, size: u32, info: P, store: P }
#[repr(C)]
struct Parameters { alpn_n: u32, alpn: P, disabled: u32, crypto_n: u32, crypto: P, flags: u32 }
#[repr(C)]
struct Credentials { version: u32, format: u32, count: u32, all: *const *const Certificate, root: P, mappers_n: u32, mappers: P, lifespan: u32, flags: u32, parameters_n: u32, parameters: *const Parameters }
#[repr(C)]
struct OldCredentials { version: u32, count: u32, all: *const *const Certificate, root: P, mappers_n: u32, mappers: P, algorithms_n: u32, algorithms: P, protocols: u32, least: u32, most: u32, lifespan: u32, flags: u32, format: u32 }
#[repr(C)]
struct Sizes { header: u32, trailer: u32, most: u32, buffers: u32, block: u32 }
#[repr(C)]
struct Uses { n: u32, all: *const *const i8 }
#[repr(C)]
struct Match { kind: u32, uses: Uses }
#[repr(C)]
struct ChainPara { size: u32, uses: Match }
#[repr(C)]
struct Https { size: u32, side: u32, checks: u32, host: *const u16 }
#[repr(C)]
struct PolicyPara { size: u32, flags: u32, extra: *const Https }
#[repr(C)]
struct PolicyStatus { size: u32, error: u32, chain: i32, element: i32, extra: P }
#[repr(C)]
struct Engine { size: u32, root: P, trust: P, other: P, more_n: u32, more: P, flags: u32, timeout: u32, cached: u32, cycle: u32, only: P, people: P, only_flags: u32 }
#[repr(C)]
struct Provider { name: *const u16, provider: *const u16, kind: u32, flags: u32, n: u32, all: P, spec: u32 }
#[repr(C)]
struct KeyName { name: *const u16, algorithm: *const u16, spec: u32, flags: u32 }

functions! { Security;
    AcquireCredentialsHandleW(P, *const u16, u32, P, P, P, P, *mut Handle, P) -> i32;
    FreeCredentialsHandle(*mut Handle) -> i32;
    InitializeSecurityContextW(*const Handle, *const Handle, *const u16, u32, u32, u32, *mut Buffers, u32, *mut Handle, *mut Buffers, *mut u32, P) -> i32;
    AcceptSecurityContext(*const Handle, *const Handle, *mut Buffers, u32, u32, *mut Handle, *mut Buffers, *mut u32, P) -> i32;
    DeleteSecurityContext(*mut Handle) -> i32;
    FreeContextBuffer(P) -> i32;
    QueryContextAttributesW(*const Handle, u32, P) -> i32;
    ApplyControlToken(*const Handle, *mut Buffers) -> i32;
    EncryptMessage(*const Handle, u32, *mut Buffers, u32) -> i32;
    DecryptMessage(*const Handle, *mut Buffers, u32, *mut u32) -> i32;
}
functions! { Crypt;
    CertOpenStore(usize, u32, usize, u32, P) -> P;
    CertCloseStore(P, u32) -> i32;
    CertAddEncodedCertificateToStore(P, u32, *const u8, u32, u32, *mut *const Certificate) -> i32;
    CertFreeCertificateContext(*const Certificate) -> i32;
    CertSetCertificateContextProperty(*const Certificate, u32, u32, *const Provider) -> i32;
    CertCreateCertificateChainEngine(*const Engine, *mut P) -> i32;
    CertFreeCertificateChainEngine(P);
    CertGetCertificateChain(P, *const Certificate, P, P, *const ChainPara, u32, P, *mut P) -> i32;
    CertFreeCertificateChain(P);
    CertVerifyCertificateChainPolicy(usize, P, *const PolicyPara, *mut PolicyStatus) -> i32;
    CryptAcquireCertificatePrivateKey(*const Certificate, u32, P, *mut usize, *mut u32, *mut i32) -> i32;
}
functions! { Crypto;
    NCryptOpenStorageProvider(*mut usize, *const u16, u32) -> i32;
    NCryptImportKey(usize, usize, *const u16, *const Buffers, *mut usize, *const u8, u32, u32) -> i32;
    NCryptOpenKey(usize, *mut usize, *const u16, u32, u32) -> i32;
    NCryptEnumKeys(usize, P, *mut *mut KeyName, *mut P, u32) -> i32;
    NCryptDeleteKey(usize, u32) -> i32;
    NCryptFreeBuffer(P) -> i32;
    NCryptFreeObject(usize) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: P, flags: u32) -> P;
    fn GetProcAddress(lib: P, name: *const i8) -> P;
    fn OpenProcess(access: u32, inherit: i32, id: u32) -> P;
    fn GetExitCodeProcess(process: P, code: *mut u32) -> i32;
    fn CloseHandle(handle: P) -> i32;
    fn GetLastError() -> u32;
}

struct Loaded { sec: Security, crypt: Crypt, keys: Crypto }
fn ssl() -> Result<&'static Loaded, i64> {
    static LOADED: OnceLock<Option<Loaded>> = OnceLock::new();
    LOADED.get_or_init(|| {
        // SAFETY: librerías del sistema, de su carpeta (LOAD_LIBRARY_SEARCH_SYSTEM32).
        let from = |name: &str| unsafe { LoadLibraryExW(wide(name).as_ptr(), null_mut(), 0x800) };
        let (sec, crypt, keys) = (from("secur32.dll"), from("crypt32.dll"), from("ncrypt.dll"));
        if sec.is_null() || crypt.is_null() || keys.is_null() { return None; }
        let find = |lib: P| move |name: &CStr| unsafe { GetProcAddress(lib, name.as_ptr().cast()) };
        Some(Loaded { sec: Security::find(find(sec))?, crypt: Crypt::find(find(crypt))?, keys: Crypto::find(find(keys))? })
    }).as_ref().ok_or(code::NO_TLS)
}
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Con TLS 1.2 y 1.3; en un Windows que no conoce el 1.3, con 1.2.
fn credentials(l: &Loaded, cert: Option<*const Certificate>) -> Option<Handle> {
    let server = cert.is_some();
    let count = u32::from(server);
    let all = cert.as_ref().map_or(null(), |c| c as *const *const Certificate);
    let flags = 0x0040_0000 | if server { 0x2 | 0x1_0000 } else { 0x8 | 0x10 };
    let name = wide("Microsoft Unified Security Protocol Provider");
    let parameters = Parameters { alpn_n: 0, alpn: null_mut(), disabled: !if server { 0x400 | 0x1000 } else { 0x800 | 0x2000 }, crypto_n: 0, crypto: null_mut(), flags: 0 };
    let now = Credentials { version: 5, format: 0, count, all, root: null_mut(), mappers_n: 0, mappers: null_mut(), lifespan: 0, flags, parameters_n: 1, parameters: &parameters };
    let old = OldCredentials { version: 4, count, all, root: null_mut(), mappers_n: 0, mappers: null_mut(), algorithms_n: 0, algorithms: null_mut(), protocols: if server { 0x400 } else { 0x800 }, least: 0, most: 0, lifespan: 0, flags, format: 0 };
    let mut made = [0; 2];
    let mut ask = |p: P| unsafe { (l.sec.AcquireCredentialsHandleW)(null_mut(), name.as_ptr(), if server { 1 } else { 2 }, null_mut(), p, null_mut(), null_mut(), &mut made, null_mut()) == 0 };
    (ask(&raw const now as P) || ask(&raw const old as P)).then_some(made)
}

/// Certificados en un almacén de la memoria.
struct Store(P);
impl Drop for Store { fn drop(&mut self) { if let Ok(l) = ssl() { unsafe { (l.crypt.CertCloseStore)(self.0, 0); } } } }
fn store(l: &Loaded, all: &[u8]) -> Option<(Store, Cert)> {
    unsafe {
        let made = Store((l.crypt.CertOpenStore)(2, 0, 0, 0, null_mut()));
        let mut first = null();
        for (i, der) in pieces(all)?.iter().enumerate() {
            let good = (l.crypt.CertAddEncodedCertificateToStore)(made.0, 1, der.as_ptr(), der.len() as u32, 4, if i == 0 { &mut first } else { null_mut() }) != 0;
            if !good { if !first.is_null() { drop(Cert(first)); } return None; }
        }
        Some((made, Cert(first)))
    }
}
struct Cert(*const Certificate);
impl Cert { fn der(&self) -> &[u8] { unsafe { std::slice::from_raw_parts((*self.0).der, (*self.0).size as usize) } } }
impl Drop for Cert { fn drop(&mut self) { if let Ok(l) = ssl() { unsafe { (l.crypt.CertFreeCertificateContext)(self.0); } } } }

/// El certificado de un puerto y su clave. Lo comparten sus conexiones.
#[derive(Clone)]
pub struct Keys(Arc<Secret>);
struct Secret { credentials: Option<Handle>, cert: Cert, _store: Store, provider: usize, key: usize }
impl Drop for Secret {
    fn drop(&mut self) {
        let Ok(l) = ssl() else { return };
        unsafe {
            if let Some(c) = &mut self.credentials { (l.sec.FreeCredentialsHandle)(c); }
            if self.key != 0 && (l.keys.NCryptDeleteKey)(self.key, 0) != 0 { (l.keys.NCryptFreeObject)(self.key); }
            if self.provider != 0 { (l.keys.NCryptFreeObject)(self.provider); }
        }
    }
}
/// Borra las claves de los programas que se cortaron sin cerrar.
unsafe fn sweep(l: &Loaded, provider: usize) {
    unsafe {
        let (mut one, mut state) = (null_mut::<KeyName>(), null_mut());
        while (l.keys.NCryptEnumKeys)(provider, null_mut(), &mut one, &mut state, 0x40) == 0 {
            let name = (*one).name;
            let n = (0..).take_while(|i| *name.add(*i) != 0).count();
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(name, n));
            if let Some(id) = text.strip_prefix("nexo-tls-").and_then(|r| r.split('-').next()).and_then(|r| r.parse().ok()) {
                let owner = OpenProcess(0x1000, 0, id);
                let gone = if owner.is_null() { GetLastError() == 87 } else { let mut end = 259; let known = GetExitCodeProcess(owner, &mut end) != 0; CloseHandle(owner); known && end != 259 };
                let mut key = 0;
                if gone && (l.keys.NCryptOpenKey)(provider, &mut key, name, 0, 0x40) == 0 && (l.keys.NCryptDeleteKey)(key, 0) != 0 { (l.keys.NCryptFreeObject)(key); }
            }
            (l.keys.NCryptFreeBuffer)(one.cast());
        }
        if !state.is_null() { (l.keys.NCryptFreeBuffer)(state); }
    }
}
impl Keys {
    pub fn new(certificates: &[u8], key: &[u8]) -> Result<Self, i64> {
        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let l = ssl()?;
        let (kept, cert) = store(l, certificates).ok_or(code::BAD_IDENTITY)?;
        let mut s = Secret { credentials: None, cert, _store: kept, provider: 0, key: 0 };
        let name = wide(&format!("nexo-tls-{}-{}", std::process::id(), MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let provider = wide("Microsoft Software Key Storage Provider");
        let mut named = Buffer { size: (name.len() * 2) as u32, kind: 45, p: name.as_ptr() as P };
        let list = Buffers { version: 0, count: 1, all: &mut named };
        let info = Provider { name: name.as_ptr(), provider: provider.as_ptr(), kind: 0, flags: 0, n: 0, all: null_mut(), spec: 0 };
        let (mut found, mut spec, mut ours) = (0, 0, 0);
        // SAFETY: todo lo que se pasa vive hasta el final de esta función; lo que se guarda lo suelta `Secret`.
        unsafe {
            if (l.keys.NCryptOpenStorageProvider)(&mut s.provider, provider.as_ptr(), 0) != 0 { return Err(code::BAD_IDENTITY); }
            sweep(l, s.provider);
            let good = (l.keys.NCryptImportKey)(s.provider, 0, wide("PKCS8_PRIVATEKEY").as_ptr(), &list, &mut s.key, key.as_ptr(), key.len() as u32, 0x40 | 0x80) == 0
                && (l.crypt.CertSetCertificateContextProperty)(s.cert.0, 2, 0, &info) != 0
                && (l.crypt.CryptAcquireCertificatePrivateKey)(s.cert.0, 0x4 | 0x40 | 0x40000, null_mut(), &mut found, &mut spec, &mut ours) != 0;
            if ours != 0 && found != 0 { (l.keys.NCryptFreeObject)(found); }
            if !good { return Err(code::BAD_IDENTITY); }
        }
        s.credentials = credentials(l, Some(s.cert.0));
        if s.credentials.is_none() { return Err(code::BAD_IDENTITY); }
        Ok(Self(Arc::new(s)))
    }
}

pub struct Side {
    l: &'static Loaded,
    keys: Option<Keys>,
    own: Handle,
    roots: Option<Store>,
    host: Vec<u16>,
    seen: Option<Cert>,
    input: Vec<u8>,
    ctx: Handle,
    begun: bool,
    head: usize,
    tail: usize,
}
impl Drop for Side {
    fn drop(&mut self) {
        unsafe {
            if self.begun { (self.l.sec.DeleteSecurityContext)(&mut self.ctx); }
            if self.keys.is_none() { (self.l.sec.FreeCredentialsHandle)(&mut self.own); }
        }
    }
}
const EMPTY: u32 = 0;
const DATA: u32 = 1;
const TOKEN: u32 = 2;
const EXTRA: u32 = 5;
const INCOMPLETE: i32 = 0x8009_0318_u32 as i32;
fn none() -> Buffer { Buffer { size: 0, kind: EMPTY, p: null_mut() } }

impl Side {
    pub fn calling(host: &str, roots: Option<&[u8]>) -> Result<Self, i64> {
        let l = ssl()?;
        let roots = match roots { None => None, Some(r) => Some(store(l, r).ok_or(code::BAD_ROOTS)?.0) };
        let own = credentials(l, None).ok_or(code::NO_TLS)?;
        let mut s = Self::called_by(l, None);
        (s.own, s.roots, s.host) = (own, roots, wide(host));
        Ok(s)
    }
    pub fn called(keys: &Keys) -> Self { Self::called_by(ssl().expect("ya cargado"), Some(keys.clone())) }
    fn called_by(l: &'static Loaded, keys: Option<Keys>) -> Self {
        Self { l, keys, own: [0; 2], roots: None, host: vec![0], seen: None, input: vec![], ctx: [0; 2], begun: false, head: 0, tail: 0 }
    }
    pub fn feed(&mut self, bytes: &[u8]) { self.input.extend_from_slice(bytes); }
    /// Quita lo ya usado: queda lo que diga `extra`, que está al final.
    fn used(&mut self, extra: usize) { self.input.drain(..self.input.len() - extra); }

    /// ¿Es de fiar el certificado, y es del equipo al que se llama?
    fn verify(&mut self) -> Result<(), i64> {
        let c = &self.l.crypt;
        // SAFETY: los punteros viven hasta el final de esta función, y cada cosa abierta se cierra.
        unsafe {
            let mut cert = null::<Certificate>();
            if (self.l.sec.QueryContextAttributesW)(&self.ctx, 0x53, &raw mut cert as P) != 0 || cert.is_null() { return Err(code::CERT_BAD); }
            let cert = Cert(cert);
            if self.seen.as_ref().is_some_and(|s| s.der() == cert.der()) { return Ok(()); }
            let uses = [c"1.3.6.1.5.5.7.3.1".as_ptr().cast::<i8>()];
            let para = ChainPara { size: size_of::<ChainPara>() as u32, uses: Match { kind: 1, uses: Uses { n: 1, all: uses.as_ptr() } } };
            let https = Https { size: size_of::<Https>() as u32, side: 2, checks: 0, host: self.host.as_ptr() };
            let policy = PolicyPara { size: size_of::<PolicyPara>() as u32, flags: 0, extra: &https };
            let mut status = PolicyStatus { size: size_of::<PolicyStatus>() as u32, error: 1, chain: 0, element: 0, extra: null_mut() };
            let (mut engine, mut chain) = (null_mut(), null_mut());
            let mut good = true;
            if let Some(roots) = &self.roots {
                let config = Engine { size: size_of::<Engine>() as u32, root: null_mut(), trust: null_mut(), other: null_mut(), more_n: 0, more: null_mut(), flags: 0, timeout: 0, cached: 0, cycle: 0, only: roots.0, people: null_mut(), only_flags: 0 };
                good = (c.CertCreateCertificateChainEngine)(&config, &mut engine) != 0;
            }
            // Con autoridades propias no se busca nada en la red (CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL).
            let flags = if self.roots.is_some() { 0x4 } else { 0 };
            good = good && (c.CertGetCertificateChain)(engine, cert.0, null_mut(), (*cert.0).store, &para, flags, null_mut(), &mut chain) != 0
                && (c.CertVerifyCertificateChainPolicy)(4, chain, &policy, &mut status) != 0;
            if !chain.is_null() { (c.CertFreeCertificateChain)(chain); }
            if !engine.is_null() { (c.CertFreeCertificateChainEngine)(engine); }
            self.seen = Some(cert);
            match status.error {
                0 if good => Ok(()),
                0x800B_0101 | 0x800B_0102 => Err(code::CERT_DATE),
                0x800B_010F => Err(code::CERT_NAME),
                0x800B_0109 | 0x800B_010A | 0x800B_0112 => Err(code::CERT_UNKNOWN),
                _ => Err(code::CERT_BAD),
            }
        }
    }
    /// Una vuelta del acuerdo, o la despedida, que va igual.
    fn turn(&mut self, input: Option<&mut Buffers>, out: &mut Vec<u8>) -> i32 {
        let mut made = [Buffer { size: 0, kind: TOKEN, p: null_mut() }, Buffer { size: 0, kind: 17, p: null_mut() }];
        let mut list = Buffers { version: 0, count: 2, all: made.as_mut_ptr() };
        let input = input.map_or(null_mut(), |b| b as *mut Buffers);
        let before = self.ctx;
        let now = if self.begun { &raw const before } else { null() };
        let mut got = 0;
        // SAFETY: los búferes viven durante la llamada; los que da Schannel se sueltan aquí.
        unsafe {
            let s = match &self.keys {
                Some(k) => (self.l.sec.AcceptSecurityContext)(k.0.credentials.as_ref().expect("con certificado"), now, input, 0x4 | 0x8 | 0x10 | 0x100 | 0x8000 | 0x10000, 0, &mut self.ctx, &mut list, &mut got, null_mut()),
                None => (self.l.sec.InitializeSecurityContextW)(&self.own, now, self.host.as_ptr(), 0x4 | 0x8 | 0x10 | 0x80 | 0x100 | 0x4000 | 0x8000 | 0x80000, 0, 0, input, 0, &mut self.ctx, &mut list, &mut got, null_mut()),
            };
            if s >= 0 { self.begun = true; }
            for b in &made {
                if b.p.is_null() { continue; }
                out.extend_from_slice(std::slice::from_raw_parts(b.p.cast::<u8>(), b.size as usize));
                (self.l.sec.FreeContextBuffer)(b.p);
            }
            s
        }
    }
    pub fn shake(&mut self, out: &mut Vec<u8>) -> Result<bool, i64> {
        let mut asked = false;
        loop {
            let begins = self.keys.is_none() && !self.begun;
            if self.input.is_empty() && !begins { return Ok(false); }
            let mut have = [Buffer { size: self.input.len() as u32, kind: TOKEN, p: self.input.as_mut_ptr().cast() }, none()];
            let mut list = Buffers { version: 0, count: 2, all: have.as_mut_ptr() };
            let s = self.turn(if begins { None } else { Some(&mut list) }, out);
            if s == INCOMPLETE { return Ok(false); }
            // Piden un certificado a quien llama: se sigue sin él.
            if s == 0x90320 && !std::mem::replace(&mut asked, true) { continue; }
            if s != 0 && s != 0x90312 { return Err(code::TLS_REFUSED); }
            let extra = if have[1].kind == EXTRA { have[1].size as usize } else { 0 };
            self.used(extra);
            if s != 0 { continue; }
            let mut sizes = Sizes { header: 0, trailer: 0, most: 0, buffers: 0, block: 0 };
            if unsafe { (self.l.sec.QueryContextAttributesW)(&self.ctx, 4, &raw mut sizes as P) } != 0 { return Err(code::TLS_REFUSED); }
            (self.head, self.tail) = (sizes.header as usize, sizes.trailer as usize);
            if self.keys.is_none() { self.verify()?; }
            return Ok(true);
        }
    }
    pub fn open(&mut self, to: &mut [u8; MOST], _out: &mut Vec<u8>, ready: &mut bool, closed: &mut bool) -> Result<usize, i64> {
        while !self.input.is_empty() && !*closed {
            let mut b = [Buffer { size: self.input.len() as u32, kind: DATA, p: self.input.as_mut_ptr().cast() }, none(), none(), none()];
            let mut list = Buffers { version: 0, count: 4, all: b.as_mut_ptr() };
            let s = unsafe { (self.l.sec.DecryptMessage)(&self.ctx, &mut list, 0, null_mut()) };
            if s == INCOMPLETE { return Ok(0); }
            let (ended, again) = (s == 0x90317, s == 0x90321);
            if s != 0 && !ended && !again { return Err(code::TLS_REFUSED); }
            let (mut got, mut extra) = (0, 0);
            for x in &b[1..] {
                if x.kind == DATA && x.size > 0 {
                    got = x.size as usize;
                    // SAFETY: es una parte de `self.input`, que no se ha tocado.
                    to[..got].copy_from_slice(unsafe { std::slice::from_raw_parts(x.p.cast::<u8>(), got) });
                }
                if x.kind == EXTRA { extra = x.size as usize; }
            }
            self.used(extra);
            *closed = ended;
            // Un mensaje del acuerdo a mitad de la conexión: lo lee `shake`.
            if again { *ready = false; }
            if got > 0 || !*ready { return Ok(got); }
        }
        Ok(0)
    }
    pub fn seal(&mut self, bytes: &[u8], out: &mut Vec<u8>) -> Result<(), i64> {
        let at = out.len();
        out.resize(at + self.head, 0);
        out.extend_from_slice(bytes);
        out.resize(at + self.head + bytes.len() + self.tail, 0);
        let p = out[at..].as_mut_ptr();
        let piece = |size: usize, kind: u32, from: usize| Buffer { size: size as u32, kind, p: p.wrapping_add(from).cast() };
        let mut b = [piece(self.head, 7, 0), piece(bytes.len(), DATA, self.head), piece(self.tail, 6, self.head + bytes.len()), none()];
        let mut list = Buffers { version: 0, count: 4, all: b.as_mut_ptr() };
        if unsafe { (self.l.sec.EncryptMessage)(&self.ctx, 0, &mut list, 0) } != 0 { return Err(code::TLS_REFUSED); }
        out.truncate(at + b[..3].iter().map(|x| x.size as usize).sum::<usize>());
        Ok(())
    }
    pub fn goodbye(&mut self, out: &mut Vec<u8>) {
        let mut kind = 1u32; // SCHANNEL_SHUTDOWN
        let mut b = Buffer { size: 4, kind: TOKEN, p: &raw mut kind as P };
        let mut list = Buffers { version: 0, count: 1, all: &mut b };
        if unsafe { (self.l.sec.ApplyControlToken)(&self.ctx, &mut list) } == 0 { self.turn(None, out); }
    }
}
