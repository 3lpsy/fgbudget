// JavaScript's own answers for `matches` patterns: `new RegExp(pattern).test(text)`, both
// lower-cased first as upstream's string conditions do. A pattern that throws answers false.
import fs from 'node:fs';
const patterns = [
  '^corner \\w+ \\d+$', 'shop\\d', 'fo**', 'a+*', 'a{2}{3}', 'a*??', '*a', '(*a)', 'a|*', '^*a', '$*', '\\b+a',
  'a{', 'a{,2}', 'x{2}', 'x{2,}', 'x{1,2}y', 'x{2,1}', '{2}', 'a}', 'a]', ']', '(', ')', '(a', 'a)', '()', '(|a)b',
  '(?:ab)+c', '(?<word>ab)c', '(?<>a)', '(?i)a', '(?i:a)', '(?P<n>a)', '(?#c)a',
  'a.c', '^.$', '^..$', '\\.', 'a\\/b', 'a\\-b', '\\$5', '\\^', '\\*', 'c\\+\\+', '\\(x\\)', '\\[x\\]', '\\{x\\}', '\\|',
  '\\d\\d', '\\D', '^\\w+$', '\\W', 'a\\sb', '^\\S+$', '\\bcat\\b', '\\Bcat', 'cat\\B', '\\bé', 'é\\b',
  '\\t', 'a\\nb', '\\x41', '\\x61', '\\x6', '\\u0061b', '\\u00e9', '\\u12', '\\u{61}', 'u{2}', '\\0', '\\01', '\\1', '(a)\\1', '\\8',
  '\\ca', '\\cj', '\\c1', '\\c', '\\k', '\\p{L}', '\\pl', '\\a', '\\e', '\\z', '\\h', '\\q', '\\_', '\\ ', '\\#', '\\&', '\\~', '\\@', '\\é',
  '[abc]', '[^abc]', '[a-c]x', '[c-a]', '[]', '[^]', '[]a]', '[^]a]', '[a', '[\\d-z]', '[a-\\d]', '[\\w-]', '[-a]', '[a-]', '[--0]', '[\\-a]',
  '[\\b]', '[\\B]', '[.]', '[*+?]', '[[]', '[[:alpha:]]', '[a&&b]', '[a--b]', '[a~~b]', '[\\]]', '[^\\]]x', '[\\^a]', '[a^]', '[\\s]x', '[\\S]', '[^\\s]', '[^\\S]', '[\\D\\d]', '[\\x41-\\x5a]', '[\\u0061-\\u007a]+$', '[\\ca]', '[\\c]', '[\\0]', '[\\1]', '[é-ü]', '[ -~]+',
  'a b', '# x', 'a#b', 'a&b', 'x~y', 'a-b', "it's", 'a"b', 'a<b>', 'a=b', 'a!b', 'a,b', 'a;b', 'a:b', 'a%b', 'a@b', 'a`b', 'a_b', 'a/b',
  'café', 'straße', 'ⅷ', '\\d+', '\\w', '\\s', 'a\\u2028', '.',
  '(?=a)a', '(?!a)b', '(?<=a)b', '(?<!a)b', 'a(?=b)',
];
const texts = [
  '', 'a', 'aa', 'aaa', 'ab', 'abc', 'b', 'c', 'x', 'xx', 'xxy', 'xy', 'foo', 'Corner Shop 12', 'shop1', 'shopx', 'a{', 'a{,2}', 'a}', 'a]', ']', '()', 'abab c', 'ababc',
  'a.c', 'a\nc', 'a\rc', 'a c', 'a/b', 'a-b', '$5', '^', '*', 'c++', '(x)', '[x]', '{x}', '|', '12', '1', '٣', 'é', 'a b', 'a\tb', 'a b', 'a b', 'a﻿b', 'a\u0085b', 'a᠎b',
  'cat', 'concat', 'cats', 'a cat b', 'écat', 'caté', 'éa', 'aé', 'A', 'ab\u0001', '\n', 'a\nb', 'u', 'uu', '\u0000', '\u00001', '8', 'k', 'p{l}', 'pl', 'e', 'z', 'h', 'q', '_', ' ', '#', '&', '~', '@',
  'd', '-', '0', 'z-', 'w', '\b', '.', '+', '[', ':', 'alpha', '&&', '^', 'a^', 'ü', 'ö', 'hello world', '# x', 'a#b', 'a&b', 'x~y', "it's", 'a"b', 'a<b>', 'a=b', 'a!b', 'a,b', 'a;b', 'a:b', 'a%b', 'a@b', 'a`b', 'a_b',
  'café', 'CAFÉ', 'strasse', 'straße', 'Ⅷ', 'ⅷ', ' ', 'a ', '\\c', '\\ca', '\\', 'x\\c1',
];
// What fgbudget refuses although JavaScript accepts it: look-around, back-references, octal.
const refused = p => /\(\?<?[=!]|\\0?[1-9]/.test(p);
const same = [], unsupported = [];
for (const pattern of patterns) {
  let re = null;
  try { re = new RegExp(pattern.toLowerCase()); } catch {}
  const matches = texts.map((t, i) => (re !== null && re.test(t.toLowerCase()) ? i : -1)).filter(i => i >= 0);
  (refused(pattern) ? unsupported : same).push({ pattern, valid: re !== null, matches });
}
fs.writeFileSync(process.argv[2], JSON.stringify({ texts, patterns: same, unsupported }));
console.log(same.length, unsupported.map(o => o.pattern).join('  '));
