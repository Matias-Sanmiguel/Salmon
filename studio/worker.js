onmessage = async ({ data }) => {
  const bytes = Uint8Array.from(atob(data.wasm), (c) => c.charCodeAt(0));
  await wasm_bindgen({ module_or_path: bytes });
  postMessage(
    JSON.parse(wasm_bindgen.evaluate(data.source, data.word, data.limit)),
  );
};
