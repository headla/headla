//! Lists that are too much for one answer (issue #1723): the server refuses entries that take more than 64 MB together. A step sees what the
//! admin does then without making such entries: the page gets that refusal for every list that is longer than a few entries. The same way a
//! step sees a read that fails because the server is busy (issue #1802).

use super::Admin;

/// The page's `fetch` from now on: `PATH` stands for a part of the address of the list, `MOST` for the entries it may ask for at once,
/// `BODY` for the refusal.
const REFUSING: &str = r#"(() => {
  const real = window.__real_fetch ?? window.fetch.bind(window);
  window.__real_fetch = real;
  window.__refused_lists = 0;
  window.fetch = (input, init) => {
    const url = new URL(typeof input === 'string' ? input : input.url, location.href);
    if (!url.href.includes(PATH) || Number(url.searchParams.get('limit')) <= MOST) return real(input, init);
    window.__refused_lists++;
    const body = BODY;
    return Promise.resolve(new Response(JSON.stringify(body), { status: body.status, headers: { 'content-type': 'application/problem+json' } }));
  };
  return true;
})()"#;

/// The refusal of a list whose entries take too much memory.
const TOO_LONG: &str = "{ status: 400, code: 'INVALID_QUERY_PARAMETER', detail: 'The entries take more than 64 MB of memory together.' }";

/// The answer of a server that has no room for one more request.
const BUSY: &str = "{ status: 503, code: 'TEMPORARILY_UNAVAILABLE', detail: 'The server is busy. Try again in a few seconds.' }";

/// The page's own `fetch` is back; how many lists were refused.
const ANSWERING: &str = "(() => { if (!window.__real_fetch) return 0; window.fetch = window.__real_fetch; delete window.__real_fetch; return window.__refused_lists; })()";

impl Admin {
    /// Refuse each list whose address contains `path` and that asks for more than `most` entries, until [`Admin::answer_long_lists`] or the
    /// next load of the page.
    pub async fn refuse_long_lists(&self, path: &str, most: usize) -> Result<(), String> {
        self.refuse_reads(path, &most.to_string(), TOO_LONG).await
    }

    /// Answer every read whose address contains `path` as a busy server does, until [`Admin::answer_long_lists`] or the next load of the page.
    pub async fn fail_reads(&self, path: &str) -> Result<(), String> {
        self.refuse_reads(path, "-1", BUSY).await
    }

    async fn refuse_reads(&self, path: &str, most: &str, body: &str) -> Result<(), String> {
        let script = REFUSING
            .replace("PATH", &format!("{path:?}"))
            .replace("MOST", most)
            .replace("BODY", body);
        self.eval::<bool>(&script).await.map(|_| ())
    }

    /// Answer every list again. An error when none was refused: the step then saw nothing.
    pub async fn answer_long_lists(&self) -> Result<(), String> {
        match self.eval::<usize>(ANSWERING).await? {
            0 => Err("no list was refused".into()),
            _ => Ok(()),
        }
    }
}
