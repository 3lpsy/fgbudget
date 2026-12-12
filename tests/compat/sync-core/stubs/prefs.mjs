// Records what the apply path asks to be written to metadata.json.
export const saved = [];
let prefs = { id: 'vector' };
export const getPrefs = () => prefs;
export async function savePrefs(p, opts) { saved.push({ ...p }); Object.assign(prefs, p); }
