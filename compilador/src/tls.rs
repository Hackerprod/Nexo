//! Cifrado TLS para las conexiones del intérprete. `rt/nx_tls.h` hace lo mismo en C, y ahí está explicado.
//! Lo pone el sistema: OpenSSL en Linux y Schannel en Windows, y se carga la primera vez que hace falta.
use crate::rt::code;
use std::ffi::{CStr, CString, c_void};
use std::sync::OnceLock;

type P = *mut c_void;
/// Lo más que cabe en un registro, según el protocolo.
pub const MOST: usize = 16384;

pub struct Tls {
    /// Ya se han puesto de acuerdo.
    pub ready: bool,
    /// El otro lado se ha despedido.
    pub closed: bool,
    /// Nosotros también.
    pub bye: bool,
    /// Lo último que faltó fue poder enviar.
    pub writing: bool,
    /// Con qué error se quedó: ya no sirve.
    pub failed: Option<i64>,
    /// Por enviar.
    pub out: Vec<u8>,
    side: system::Side,
}
pub use system::Keys;

impl Tls {
    fn new(side: system::Side) -> Self { Self { ready: false, closed: false, bye: false, writing: false, failed: None, out: vec![], side } }
    /// Para llamar a `host`. Con `roots`, solo valen esas autoridades.
    pub fn calling(host: &str, roots: Option<&[u8]>) -> Result<Self, i64> {
        if host.is_empty() || host.contains('\0') { return Err(code::BAD_ADDRESS); }
        system::Side::calling(host, roots).map(Self::new)
    }
    /// Para contestar a quien llama a un puerto.
    pub fn called(keys: &Keys) -> Self { Self::new(system::Side::called(keys)) }
    /// Avanza el acuerdo: `false` si falta que llegue algo.
    pub fn shake(&mut self) -> Result<bool, i64> {
        let r = self.side.shake(&mut self.out);
        self.ready = matches!(r, Ok(true));
        self.kept(r)
    }
    pub fn feed(&mut self, bytes: &[u8]) { self.side.feed(bytes); }
    /// Descifra lo que haya entero. 0 si no hay nada todavía, si el otro lado acabó (`closed`) o si hay que volver a `shake`.
    pub fn open(&mut self, to: &mut [u8; MOST]) -> Result<usize, i64> {
        let r = self.side.open(to, &mut self.out, &mut self.ready, &mut self.closed);
        self.kept(r)
    }
    /// Cifra `MOST` bytes como mucho.
    pub fn seal(&mut self, bytes: &[u8]) -> Result<(), i64> { let r = self.side.seal(bytes, &mut self.out); self.kept(r) }
    pub fn say_goodbye(&mut self) {
        if !std::mem::replace(&mut self.bye, true) && self.ready && self.failed.is_none() { self.side.goodbye(&mut self.out); }
    }
    fn kept<T>(&mut self, r: Result<T, i64>) -> Result<T, i64> { if let Err(e) = r { self.failed = Some(e); } r }
}

/// Cada certificado de los que van seguidos en `all`, o `None` si alguno no está entero.
fn pieces(mut all: &[u8]) -> Option<Vec<&[u8]>> {
    let mut out = vec![];
    while !all.is_empty() {
        let (start, size) = match all { [0x30, n, ..] if *n < 0x80 => (2, *n as usize), [0x30, n @ 0x81..=0x84, rest @ ..] => {
            let k = (*n & 0x7f) as usize;
            (2 + k, rest.get(..k)?.iter().fold(0, |s, b| s << 8 | *b as usize))
        } _ => return None };
        out.push(all.get(..start + size)?);
        all = &all[start + size..];
    }
    (!out.is_empty()).then_some(out)
}

/// Las funciones de una librería del sistema, buscadas por su nombre.
macro_rules! functions {
    ($name:ident; $($f:ident($($a:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct $name { $($f: unsafe extern "system" fn($($a),*) $(-> $r)?),* }
        impl $name {
            fn find(at: impl Fn(&CStr) -> P) -> Option<Self> {
                Some(Self { $($f: {
                    let p = at(CString::new(stringify!($f)).unwrap().as_c_str());
                    if p.is_null() { return None; }
                    // SAFETY: es la función que documenta la librería con ese nombre, con estos tipos.
                    unsafe { std::mem::transmute::<P, unsafe extern "system" fn($($a),*) $(-> $r)?>(p) }
                }),* })
            }
        }
    };
}

#[cfg(unix)]
mod system {
    use super::*;
    use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong};
    use std::ptr::null_mut;
    use std::sync::Arc;

    functions! { OpenSsl;
        TLS_client_method() -> P;
        TLS_server_method() -> P;
        SSL_CTX_new(P) -> P;
        SSL_CTX_free(P);
        SSL_CTX_ctrl(P, c_int, c_long, P) -> c_long;
        SSL_CTX_set_options(P, c_ulong) -> c_ulong;
        SSL_CTX_set_default_verify_paths(P) -> c_int;
        SSL_CTX_set_verify(P, c_int, P);
        SSL_CTX_get_cert_store(P) -> P;
        SSL_CTX_use_certificate(P, P) -> c_int;
        SSL_CTX_use_PrivateKey(P, P) -> c_int;
        SSL_CTX_check_private_key(P) -> c_int;
        SSL_new(P) -> P;
        SSL_free(P);
        SSL_ctrl(P, c_int, c_long, *const c_char) -> c_long;
        SSL_get0_param(P) -> P;
        SSL_set_bio(P, P, P);
        SSL_set_connect_state(P);
        SSL_set_accept_state(P);
        SSL_do_handshake(P) -> c_int;
        SSL_read(P, *mut u8, c_int) -> c_int;
        SSL_write(P, *const u8, c_int) -> c_int;
        SSL_shutdown(P) -> c_int;
        SSL_get_error(P, c_int) -> c_int;
        SSL_get_verify_result(P) -> c_long;
        BIO_new(P) -> P;
        BIO_s_mem() -> P;
        BIO_read(P, *mut u8, c_int) -> c_int;
        BIO_write(P, *const u8, c_int) -> c_int;
        BIO_ctrl(P, c_int, c_long, P) -> c_long;
        d2i_X509(P, *mut *const u8, c_long) -> P;
        X509_free(P);
        X509_STORE_add_cert(P, P) -> c_int;
        X509_VERIFY_PARAM_set1_host(P, *const c_char, usize) -> c_int;
        X509_VERIFY_PARAM_set1_ip_asc(P, *const c_char) -> c_int;
        X509_VERIFY_PARAM_set_hostflags(P, c_uint);
        d2i_AutoPrivateKey(P, *mut *const u8, c_long) -> P;
        EVP_PKEY_free(P);
        ERR_clear_error();
    }
    #[cfg_attr(target_os = "linux", link(name = "dl"))]
    unsafe extern "C" {
        fn dlopen(name: *const c_char, how: c_int) -> P;
        fn dlsym(lib: P, name: *const c_char) -> P;
    }

    /// OpenSSL y cómo se prepara para confiar en quien confíe el sistema.
    struct Loaded { f: OpenSsl, system: Context }
    // SAFETY: OpenSSL se puede usar desde varios hilos, y `Context` solo se lee.
    unsafe impl Send for Loaded {}
    unsafe impl Sync for Loaded {}

    fn ssl() -> Result<&'static Loaded, i64> {
        static LOADED: OnceLock<Option<Loaded>> = OnceLock::new();
        LOADED.get_or_init(|| {
            let names: &[&CStr] = if cfg!(target_os = "macos") {
                // macOS no trae uno que se pueda usar: el de Homebrew, enlazado o no, o el de MacPorts.
                &[c"libssl.3.dylib", c"/opt/homebrew/opt/openssl@3/lib/libssl.3.dylib", c"/usr/local/opt/openssl@3/lib/libssl.3.dylib", c"/opt/homebrew/lib/libssl.3.dylib", c"/usr/local/lib/libssl.3.dylib", c"/opt/local/lib/libssl.3.dylib"]
            } else { &[c"libssl.so.3", c"libssl.so.1.1", c"libssl.so"] };
            // SAFETY: cargar una librería del sistema y buscar en ella. 2 = RTLD_NOW.
            unsafe {
                let lib = names.iter().map(|n| dlopen(n.as_ptr(), 2)).find(|l| !l.is_null())?;
                let f = OpenSsl::find(|n| dlsym(lib, n.as_ptr()))?;
                let system = context(&f, false);
                (f.SSL_CTX_set_verify)(system, 1, null_mut());
                (f.SSL_CTX_set_default_verify_paths)(system);
                Some(Loaded { f, system: Context(system) })
            }
        }).as_ref().ok_or(code::NO_TLS)
    }
    /// Un `SSL_CTX`, que se suelta con su dueño.
    struct Context(P);
    impl Drop for Context { fn drop(&mut self) { if let Ok(l) = ssl() { unsafe { (l.f.SSL_CTX_free)(self.0) } } } }

    unsafe fn context(f: &OpenSsl, server: bool) -> P {
        unsafe {
            let ctx = (f.SSL_CTX_new)(if server { (f.TLS_server_method)() } else { (f.TLS_client_method)() });
            assert!(!ctx.is_null(), "OpenSSL no puede preparar el cifrado");
            (f.SSL_CTX_ctrl)(ctx, 123, 0x0303, null_mut()); // SSL_CTX_set_min_proto_version: TLS 1.2
            (f.SSL_CTX_set_options)(ctx, 0x4000_0000); // SSL_OP_NO_RENEGOTIATION
            ctx
        }
    }

    /// El certificado de un puerto y su clave. Lo comparten sus conexiones.
    #[derive(Clone)]
    pub struct Keys(Arc<Context>);
    impl Keys {
        pub fn new(certificates: &[u8], key: &[u8]) -> Result<Self, i64> {
            let f = &ssl()?.f;
            let all = pieces(certificates).ok_or(code::BAD_IDENTITY)?;
            // SAFETY: cada puntero lo da OpenSSL y se suelta una vez.
            unsafe {
                (f.ERR_clear_error)();
                let made = Self(Arc::new(Context(context(f, true))));
                let ctx = made.0.0;
                for (i, der) in all.iter().enumerate() {
                    let x = (f.d2i_X509)(null_mut(), &mut der.as_ptr(), der.len() as c_long);
                    if x.is_null() { return Err(code::BAD_IDENTITY); }
                    // 89: SSL_CTX_add0_chain_cert, que se queda con él.
                    let good = if i == 0 { (f.SSL_CTX_use_certificate)(ctx, x) == 1 } else { (f.SSL_CTX_ctrl)(ctx, 89, 0, x) != 0 };
                    if i == 0 || !good { (f.X509_free)(x); }
                    if !good { return Err(code::BAD_IDENTITY); }
                }
                let pkey = (f.d2i_AutoPrivateKey)(null_mut(), &mut key.as_ptr(), key.len() as c_long);
                if pkey.is_null() { return Err(code::BAD_IDENTITY); }
                let good = (f.SSL_CTX_use_PrivateKey)(ctx, pkey) == 1 && (f.SSL_CTX_check_private_key)(ctx) == 1;
                (f.EVP_PKEY_free)(pkey);
                if good { Ok(made) } else { Err(code::BAD_IDENTITY) }
            }
        }
    }

    pub struct Side { f: &'static OpenSsl, ssl: P, rbio: P, wbio: P }
    impl Drop for Side { fn drop(&mut self) { unsafe { (self.f.SSL_free)(self.ssl) } } }
    impl Side {
        unsafe fn begin(f: &'static OpenSsl, ctx: P) -> Self {
            unsafe {
                let (ssl, rbio, wbio) = ((f.SSL_new)(ctx), (f.BIO_new)((f.BIO_s_mem)()), (f.BIO_new)((f.BIO_s_mem)()));
                assert!(!ssl.is_null() && !rbio.is_null() && !wbio.is_null(), "OpenSSL no puede preparar el cifrado");
                (f.SSL_set_bio)(ssl, rbio, wbio);
                Self { f, ssl, rbio, wbio }
            }
        }
        pub fn calling(host: &str, roots: Option<&[u8]>) -> Result<Self, i64> {
            let l = ssl()?;
            let f = &l.f;
            let name = CString::new(host).unwrap();
            // SAFETY: como en `Keys::new`. `SSL_new` guarda su propia cuenta del contexto.
            unsafe {
                (f.ERR_clear_error)();
                let own;
                let mut ctx = l.system.0;
                if let Some(roots) = roots {
                    own = Context(context(f, false));
                    ctx = own.0;
                    (f.SSL_CTX_set_verify)(ctx, 1, null_mut());
                    for der in pieces(roots).ok_or(code::BAD_ROOTS)? {
                        let x = (f.d2i_X509)(null_mut(), &mut der.as_ptr(), der.len() as c_long);
                        if x.is_null() { return Err(code::BAD_ROOTS); }
                        (f.X509_STORE_add_cert)((f.SSL_CTX_get_cert_store)(ctx), x);
                        (f.X509_free)(x);
                    }
                }
                let s = Self::begin(f, ctx);
                let param = (f.SSL_get0_param)(s.ssl);
                (f.X509_VERIFY_PARAM_set_hostflags)(param, 4); // X509_CHECK_FLAG_NO_PARTIAL_WILDCARDS
                if (f.X509_VERIFY_PARAM_set1_ip_asc)(param, name.as_ptr()) == 0 {
                    (f.ERR_clear_error)();
                    // SSL_set_tlsext_host_name. Sin nombre que comprobar no se sigue.
                    if (f.X509_VERIFY_PARAM_set1_host)(param, name.as_ptr(), 0) == 0 || (f.SSL_ctrl)(s.ssl, 55, 0, name.as_ptr()) == 0 { return Err(code::BAD_ADDRESS); }
                }
                (f.SSL_set_connect_state)(s.ssl);
                Ok(s)
            }
        }
        pub fn called(keys: &Keys) -> Self {
            let f = &ssl().expect("ya cargado").f;
            unsafe {
                let s = Self::begin(f, keys.0.0);
                (f.SSL_set_accept_state)(s.ssl);
                s
            }
        }
        fn drain(&mut self, out: &mut Vec<u8>) {
            unsafe {
                let n = (self.f.BIO_ctrl)(self.wbio, 10, 0, null_mut()).max(0) as usize; // BIO_pending
                let at = out.len();
                out.resize(at + n, 0);
                if n > 0 { (self.f.BIO_read)(self.wbio, out[at..].as_mut_ptr(), n as c_int); }
            }
        }
        /// Falta que llegue algo, o qué falló.
        fn waits(&self, r: c_int) -> Result<(), c_int> {
            match unsafe { (self.f.SSL_get_error)(self.ssl, r) } { 2 | 3 => Ok(()), e => Err(e) } // SSL_ERROR_WANT_READ, SSL_ERROR_WANT_WRITE
        }
        pub fn feed(&mut self, bytes: &[u8]) { unsafe { (self.f.BIO_write)(self.rbio, bytes.as_ptr(), bytes.len() as c_int); } }
        pub fn shake(&mut self, out: &mut Vec<u8>) -> Result<bool, i64> {
            let r = unsafe { (self.f.ERR_clear_error)(); (self.f.SSL_do_handshake)(self.ssl) };
            self.drain(out);
            if r == 1 { return Ok(true); }
            self.waits(r).map(|()| false).map_err(|_| match unsafe { (self.f.SSL_get_verify_result)(self.ssl) } {
                0 => code::TLS_REFUSED,
                9 | 10 => code::CERT_DATE,
                62..=64 => code::CERT_NAME,
                2 | 18..=21 => code::CERT_UNKNOWN,
                _ => code::CERT_BAD,
            })
        }
        pub fn open(&mut self, to: &mut [u8; MOST], out: &mut Vec<u8>, _ready: &mut bool, closed: &mut bool) -> Result<usize, i64> {
            let r = unsafe { (self.f.ERR_clear_error)(); (self.f.SSL_read)(self.ssl, to.as_mut_ptr(), MOST as c_int) };
            self.drain(out);
            if r > 0 { return Ok(r as usize); }
            match self.waits(r) { Ok(()) => Ok(0), Err(6) => { *closed = true; Ok(0) } Err(_) => Err(code::TLS_REFUSED) } // SSL_ERROR_ZERO_RETURN
        }
        pub fn seal(&mut self, bytes: &[u8], out: &mut Vec<u8>) -> Result<(), i64> {
            let r = unsafe { (self.f.ERR_clear_error)(); (self.f.SSL_write)(self.ssl, bytes.as_ptr(), bytes.len() as c_int) };
            self.drain(out);
            if r as usize == bytes.len() { Ok(()) } else { Err(code::TLS_REFUSED) }
        }
        pub fn goodbye(&mut self, out: &mut Vec<u8>) {
            unsafe { (self.f.ERR_clear_error)(); (self.f.SSL_shutdown)(self.ssl); }
            self.drain(out);
        }
    }
}

#[cfg(windows)]
#[path = "tls/windows.rs"]
mod system;
