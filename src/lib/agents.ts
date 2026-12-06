// Zenless Zone Zero agents, used to tag and filter mods by character.
// The store's agent list comes live from GameBanana; this list is the
// fallback and the matcher for mods installed from files or found in Mods.
export const AGENTS = [
  "Alexandrina Sebastiane", "Alice Thymefield", "Anby Demara", "Anton Ivanov", "Aria", "Asaba Harumasa", "Astra Yao",
  "Banyue", "Belle", "Ben Bigger", "Billy Kid", "Burnice White", "Caesar King", "Cissia", "Claret Flint", "Corin Wickes",
  "Dialyn", "Ellen Joe", "Evelyn Chevalier", "Grace Howard", "Hoshimi Miyabi", "Hugo Vlad", "Jane Doe", "Ju Fufu", "Kafka",
  "Koleda Belobog", "Komano Manato", "Lighter", "Lucia Elowen", "Luciana de Montefio", "Nangong Yu", "Nekomiya Mana",
  "Nicole Demara", "Norma Hollowell", "Orphie Magnusson", "Pan Yinhu", "Phoenix Reffaella", "Piper Wheel", "Promeia",
  "Pulchra Fellini", "Pyrois", "Qingyi", "Remielle Dan", "Robin", "Roxy Ifrita Pryce", "Seed", "Seth Lowell",
  "Severian Lowell", "Sigrid de L'Azur", "Soldier 0 Anby", "Soldier 11", "Soukaku", "Starlight Billy", "Sunbringer", "Sunna",
  "Trigger", "Velina Airgid", "Vivian Banshee", "Von Lycaon", "Wise", "Yanagi Tsukishiro", "Ye Shunguang", "Yidhari Murphy",
  "Yixuan", "Yuzuha Ukinami", "Zhao", "Zhu Yuan",
];

// Names people use in mod titles and folder names besides the full name.
const ALIASES: Record<string, string[]> = {
  "Alexandrina Sebastiane": ["Rina"],
  "Hoshimi Miyabi": ["Miyabi"],
  "Von Lycaon": ["Lycaon"],
  "Nekomiya Mana": ["Nekomata", "Neko"],
  "Asaba Harumasa": ["Harumasa"],
  "Yanagi Tsukishiro": ["Yanagi"],
  "Soldier 0 Anby": ["S0 Anby", "Soldier0Anby", "S0Anby"],
  "Soldier 11": ["Soldier11", "S11"],
  "Komano Manato": ["Manato"],
  "Ju Fufu": ["Jufufu", "Fufu"],
  "Pan Yinhu": ["Yinhu"],
  "Starlight Billy": [],
  "Sigrid de L'Azur": ["Sigrid"],
  "Luciana de Montefio": ["Lucy", "Luciana"],
};

// Single-word agents whose name is also a common word only match as a whole word.
const words = (s: string) => s.split(/[^a-z0-9]+/i).filter(Boolean);
const pattern = (s: string) => new RegExp(`(^|[^a-z])${words(s).join("[\\s._\\-]*")}(?![a-z])`, "i");

function patternsFor(agent: string): RegExp[] {
  const w = words(agent);
  // Most mods use the first name ("Ellen", "Evelyn"); some only the family name.
  const names = [agent, ...(ALIASES[agent] ?? [])];
  if (w.length > 1 && !/^(Soldier|Starlight|Sunbringer)/.test(agent)) names.push(w[0]);
  if (w.length === 2 && !["Doe", "Kid", "White", "King", "Joe", "Wheel"].includes(w[1])) names.push(w[1]);
  return names.filter((n) => n.length >= 3).map(pattern);
}

const PATTERNS = AGENTS.map((a) => ({ agent: a, res: patternsFor(a) }));
const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, "");

/** Agent a mod is for: the store category when it names one, else the first
 * agent named in the mod's name, folder or .ini file names. */
export function agentOf(m: { name: string; category?: string; folder?: string; inis?: string[] }): string | null {
  if (m.category) {
    const c = norm(m.category);
    const hit = AGENTS.find((a) => norm(a) === c);
    if (hit) return hit;
  }
  // Specific variants ("Soldier 0 Anby", "Starlight Billy") before the plain name.
  const ordered = [...PATTERNS].sort((a, b) => b.agent.length - a.agent.length);
  for (const text of [m.name, m.folder ?? "", ...(m.inis ?? []).map((i) => i.replace(/\.ini$/i, ""))]) {
    if (!text) continue;
    // CamelCase file names: "EllenBody" -> "Ellen Body".
    const spaced = text.replace(/([a-z])([A-Z])/g, "$1 $2");
    const hit = ordered.find(({ res }) => res.some((r) => r.test(spaced)));
    if (hit) return hit.agent;
  }
  return null;
}
