// Zero-dependency ESM loader for `rulen_wasm.wasm` (works in Browser, Deno, Bun, Cloudflare Workers, Node 20+).
export async function loadRulen(wasmBytesOrUrl) {
  const bytes =
    wasmBytesOrUrl instanceof ArrayBuffer || ArrayBuffer.isView(wasmBytesOrUrl)
      ? wasmBytesOrUrl
      : await (await fetch(wasmBytesOrUrl)).arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const ex = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();

  function writeUtf8(str) {
    const data = enc.encode(str);
    const ptr = ex.rulen_alloc(data.length);
    new Uint8Array(ex.memory.buffer, ptr, data.length).set(data);
    return [ptr, data.length];
  }

  return {
    renderSvg(source, { theme = "linear-dark", autofix = true, sketch = false } = {}) {
      const [sp, sl] = writeUtf8(source);
      const [tp, tl] = writeUtf8(theme);
      const flags = (autofix ? 1 : 0) | (sketch ? 2 : 0);
      const rc = ex.rulen_render_svg(sp, sl, tp, tl, flags);
      ex.rulen_dealloc(sp, sl);
      ex.rulen_dealloc(tp, tl);
      const out = dec.decode(
        new Uint8Array(ex.memory.buffer, ex.rulen_result_ptr(), ex.rulen_result_len())
      );
      if (rc !== 0) throw new Error(out);
      return out;
    },
  };
}
