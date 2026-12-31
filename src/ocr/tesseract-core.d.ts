declare module "tesseract.js-core/tesseract-core-simd-lstm.js" {
  const create: (options: { wasmBinary: Uint8Array; print?: (s: string) => void; printErr?: (s: string) => void }) => Promise<unknown>;
  export default create;
}
