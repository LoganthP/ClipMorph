/* Runs Firefox's translation engine (bergamot-translator, MPL-2.0) off the UI thread.
 * It receives text and model files from the page and has no network code of its own. */
importScripts("bergamot-translator.js");

const ALIGNMENT = { model: 256, lex: 64, vocab: 64, srcvocab: 64, trgvocab: 64 };
const CONFIG = `
  beam-size: 1
  normalize: 1.0
  word-penalty: 0
  max-length-break: 128
  mini-batch-words: 1024
  workspace: 128
  max-length-factor: 3.0
  skip-cost: true
  cpu-threads: 0
  quiet: true
  quiet-translation: true
  gemm-precision: int8shiftAlphaAll
  alignment: soft
`;

let engine;
const models = new Map();

const start = () => (engine ??= (async () => {
  const response = await fetch("bergamot-translator.wasm");
  if (!response.ok) throw new Error("engine file missing");
  const wasmBinary = await response.arrayBuffer();
  return new Promise((resolve, reject) => {
    const bergamot = loadBergamot({
      INITIAL_MEMORY: 41943040, wasmBinary, print() {}, printErr() {},
      onAbort: () => reject(new Error("engine stopped")),
      onRuntimeInitialized: async () => {
        await Promise.resolve(); // `bergamot` is assigned after this callback starts
        resolve({ bergamot, service: new bergamot.BlockingService({ cacheSize: 0 }) });
      },
    });
  });
})());

function build(bergamot, { from, to, files }) {
  const memory = {};
  for (const [kind, buffer] of Object.entries(files)) {
    memory[kind] = new bergamot.AlignedMemory(buffer.byteLength, ALIGNMENT[kind]);
    memory[kind].getByteArrayView().set(new Uint8Array(buffer));
  }
  const vocabs = new bergamot.AlignedMemoryList();
  for (const v of memory.vocab ? [memory.vocab] : [memory.srcvocab, memory.trgvocab]) vocabs.push_back(v);
  return new bergamot.TranslationModel(from, to, CONFIG, memory.model, memory.lex, vocabs, null);
}

function translate({ bergamot, service }, route, text) {
  const messages = new bergamot.VectorString();
  const options = new bergamot.VectorResponseOptions();
  messages.push_back(text);
  options.push_back({ qualityScores: false, alignment: false, html: false });
  const out = route.length === 1 ? service.translate(route[0], messages, options) : service.translateViaPivoting(route[0], route[1], messages, options);
  const result = out.get(0).getTranslatedText();
  messages.delete();
  options.delete();
  out.delete();
  return result;
}

self.onmessage = async ({ data }) => {
  try {
    const running = await start();
    for (const pack of data.packs) if (pack.files) models.set(pack.key, build(running.bergamot, pack));
    const route = data.packs.map((p) => models.get(p.key));
    // Line by line, so layout is kept exactly and progress is real.
    const parts = data.text.split(/(\r?\n)/);
    const total = parts.length;
    for (let i = 0; i < total; i++) {
      if (parts[i].trim()) {
        const [, lead, body, tail] = parts[i].match(/^(\s*)([\s\S]*?)(\s*)$/);
        parts[i] = lead + translate(running, route, body) + tail;
        self.postMessage({ id: data.id, progress: (i + 1) / total });
      }
    }
    self.postMessage({ id: data.id, result: parts.join("") });
  } catch (e) {
    self.postMessage({ id: data.id, error: String(e?.message ?? e) });
  }
};
