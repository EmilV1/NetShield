import { Globe } from 'lucide-react';

const FLAG_PAIR_RE = /[\u{1F1E6}-\u{1F1FF}]{2}/gu;

const COUNTRY_KEYWORDS: [string, string[]][] = [
  ['DE', ['germany', 'deutschland', 'германи', 'frankfurt', 'франкфурт', 'berlin', 'берлин', 'munich', 'мюнхен', 'nuremberg', 'нюрнберг', 'falkenstein']],
  ['NL', ['netherlands', 'holland', 'нидерланд', 'голланди', 'amsterdam', 'амстердам', 'rotterdam', 'роттердам']],
  ['US', ['united states', 'usa', 'america', 'сша', 'америк', 'new york', 'нью-йорк', 'los angeles', 'лос-анджелес', 'miami', 'майами', 'chicago', 'чикаго', 'dallas', 'даллас', 'seattle', 'сиэтл', 'ashburn', 'silicon valley', 'san jose', 'phoenix', 'atlanta', 'denver']],
  ['FI', ['finland', 'финлянди', 'helsinki', 'хельсинки', 'tuusula', 'espoo']],
  ['SE', ['sweden', 'швеци', 'stockholm', 'стокгольм', 'malmo', 'gothenburg']],
  ['GB', ['united kingdom', 'great britain', 'britain', 'england', 'великобритани', 'англи', 'london', 'лондон', 'manchester', 'манчестер']],
  ['FR', ['france', 'франци', 'paris', 'париж', 'marseille', 'марсель', 'strasbourg', 'lyon']],
  ['CH', ['switzerland', 'швейцари', 'zurich', 'цюрих', 'geneva', 'женев', 'basel']],
  ['PL', ['poland', 'польш', 'warsaw', 'варшав', 'krakow', 'краков', 'gdansk', 'гданьск']],
  ['TR', ['turkey', 'turkiye', 'türkiye', 'турци', 'istanbul', 'стамбул', 'ankara', 'анкар', 'izmir']],
  ['AT', ['austria', 'австри', 'vienna', 'вена']],
  ['CZ', ['czech', 'czechia', 'чехи', 'prague', 'праг']],
  ['ES', ['spain', 'испани', 'madrid', 'мадрид', 'barcelona', 'барселон']],
  ['IT', ['italy', 'итали', 'milan', 'милан', 'rome', 'рим', 'palermo']],
  ['NO', ['norway', 'норвеги', 'oslo', 'осло', 'sandefjord']],
  ['DK', ['denmark', 'дани', 'copenhagen', 'копенгаген']],
  ['BE', ['belgium', 'бельги', 'brussels', 'брюссел', 'antwerp']],
  ['IE', ['ireland', 'ирланди', 'dublin', 'дублин']],
  ['LV', ['latvia', 'латви', 'riga', 'рига']],
  ['LT', ['lithuania', 'литв', 'vilnius', 'вильнюс', 'kaunas']],
  ['EE', ['estonia', 'эстони', 'tallinn', 'таллин']],
  ['RU', ['russia', 'росси', 'moscow', 'москв', 'saint petersburg', 'st petersburg', 'петербург', 'питер', 'spb', 'novosibirsk', 'новосибирск', 'ekaterinburg', 'екатеринбург', 'kazan', 'казань']],
  ['KZ', ['kazakhstan', 'казахстан', 'almaty', 'алматы', 'astana', 'астан']],
  ['UA', ['ukraine', 'украин', 'kyiv', 'kiev', 'киев', 'kharkiv', 'odesa']],
  ['BY', ['belarus', 'беларус', 'белорусс', 'minsk', 'минск']],
  ['GE', ['georgia', 'грузи', 'tbilisi', 'тбилиси', 'batumi']],
  ['AM', ['armenia', 'армени', 'yerevan', 'ереван']],
  ['MD', ['moldova', 'молдов', 'молдав', 'chisinau', 'кишин']],
  ['RO', ['romania', 'румыни', 'bucharest', 'бухарест']],
  ['BG', ['bulgaria', 'болгари', 'sofia', 'софия']],
  ['HU', ['hungary', 'венгри', 'budapest', 'будапешт']],
  ['GR', ['greece', 'греци', 'athens', 'афин']],
  ['PT', ['portugal', 'португали', 'lisbon', 'лиссабон']],
  ['CY', ['cyprus', 'кипр', 'limassol', 'лимасол', 'nicosia']],
  ['LU', ['luxembourg', 'люксембург']],
  ['RS', ['serbia', 'серби', 'belgrade', 'белград']],
  ['IS', ['iceland', 'исланди', 'reykjavik', 'рейкьявик']],
  ['CA', ['canada', 'канад', 'toronto', 'торонто', 'montreal', 'монреал', 'vancouver', 'ванкувер']],
  ['JP', ['japan', 'япони', 'tokyo', 'токио', 'osaka', 'осак']],
  ['SG', ['singapore', 'сингапур']],
  ['HK', ['hong kong', 'hongkong', 'гонконг']],
  ['KR', ['south korea', 'korea', 'коре', 'seoul', 'сеул']],
  ['TW', ['taiwan', 'тайван', 'taipei', 'тайбэй']],
  ['AE', ['united arab emirates', 'uae', 'оаэ', 'эмират', 'dubai', 'дубай', 'abu dhabi']],
  ['IL', ['israel', 'израил', 'tel aviv', 'тель-авив', 'jerusalem']],
  ['IN', ['india', 'инди', 'mumbai', 'мумбаи', 'delhi', 'дели', 'bangalore']],
  ['AU', ['australia', 'австрали', 'sydney', 'сидней', 'melbourne', 'мельбурн']],
  ['BR', ['brazil', 'бразили', 'sao paulo', 'são paulo', 'сан-паулу']],
  ['SK', ['slovakia', 'словаки', 'bratislava', 'братислав']],
  ['HR', ['croatia', 'хорвати', 'zagreb', 'загреб']],
  ['SI', ['slovenia', 'словени', 'ljubljana', 'любян']],
  ['VN', ['vietnam', 'вьетнам', 'hanoi', 'ho chi minh']],
  ['TH', ['thailand', 'таиланд', 'bangkok', 'бангкок']],
  ['ID', ['indonesia', 'индонези', 'jakarta', 'джакарт']],
  ['AL', ['albania', 'албани', 'tirana', 'тиран']],
  ['MX', ['mexico', 'мексик']],
  ['AR', ['argentina', 'аргентин', 'buenos aires']],
  ['NZ', ['new zealand', 'новая зеланди', 'auckland']],
  ['ZA', ['south africa', 'юар', 'johannesburg']],
];

const KNOWN_CODES = new Set(COUNTRY_KEYWORDS.map(([c]) => c));
const AMBIGUOUS_CODES = new Set(['IN', 'IS', 'AT', 'NO', 'BE', 'ME', 'AM', 'BY', 'IT', 'OR']);

export function detectCountryCode(serverName: string): string | null {
  if (!serverName) return null;

  // 1. Direct Unicode regional-indicator flag pair (e.g. 🇩🇪 -> DE)
  const flagMatch = serverName.match(FLAG_PAIR_RE);
  if (flagMatch && flagMatch[0]) {
    const chars = Array.from(flagMatch[0]);
    if (chars.length === 2) {
      const a = (chars[0].codePointAt(0) ?? 0) - 0x1f1e6 + 65;
      const b = (chars[1].codePointAt(0) ?? 0) - 0x1f1e6 + 65;
      if (a >= 65 && a <= 90 && b >= 65 && b <= 90) {
        return String.fromCharCode(a, b);
      }
    }
  }

  // 2. Country or major city name (Russian & English)
  const lower = serverName.toLowerCase();
  for (const [code, keywords] of COUNTRY_KEYWORDS) {
    for (const kw of keywords) {
      if (lower.includes(kw)) {
        return code;
      }
    }
  }

  // 3. Explicit bracketed/leading ISO code (e.g. "[DE]", "NL-1", "UK London")
  const bracketMatch = serverName.match(/[\[({]\s*([A-Z]{2})\s*[\])}]/);
  if (bracketMatch) {
    const raw = bracketMatch[1] === 'UK' ? 'GB' : bracketMatch[1];
    if (KNOWN_CODES.has(raw)) return raw;
  }

  const leadingMatch = serverName.trim().match(/^([A-Z]{2})(?:[\s\-_.:|0-9]|$)/);
  if (leadingMatch) {
    const raw = leadingMatch[1] === 'UK' ? 'GB' : leadingMatch[1];
    if (KNOWN_CODES.has(raw)) return raw;
  }

  const tokens = serverName.split(/[\s\-_.:|/]+/);
  for (const tok of tokens) {
    if (tok.length !== 2) continue;
    const raw = tok === 'UK' ? 'GB' : tok;
    if (KNOWN_CODES.has(raw) && !AMBIGUOUS_CODES.has(raw) && tok === tok.toUpperCase()) {
      return raw;
    }
  }

  return null;
}

export function cleanServerName(name: string): string {
  const cleaned = name
    .replace(FLAG_PAIR_RE, '')
    .replace(/\s{2,}/g, ' ')
    .trim();
  return cleaned || name;
}

function renderFlagGraphic(code: string) {
  switch (code) {
    case 'DE':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#1F1F1F" />
          <rect width="20" height="4.67" y="4.67" fill="#DD0000" />
          <rect width="20" height="4.67" y="9.33" fill="#FFCE00" />
        </>
      );
    case 'NL':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#AE1C28" />
          <rect width="20" height="4.67" y="4.67" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="9.33" fill="#21468B" />
        </>
      );
    case 'RU':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="4.67" fill="#0039A6" />
          <rect width="20" height="4.67" y="9.33" fill="#D52B1E" />
        </>
      );
    case 'FR':
      return (
        <>
          <rect width="6.67" height="14" x="0" fill="#002395" />
          <rect width="6.67" height="14" x="6.67" fill="#FFFFFF" />
          <rect width="6.67" height="14" x="13.33" fill="#ED2939" />
        </>
      );
    case 'IT':
      return (
        <>
          <rect width="6.67" height="14" x="0" fill="#009246" />
          <rect width="6.67" height="14" x="6.67" fill="#FFFFFF" />
          <rect width="6.67" height="14" x="13.33" fill="#CE2B37" />
        </>
      );
    case 'IE':
      return (
        <>
          <rect width="6.67" height="14" x="0" fill="#169B62" />
          <rect width="6.67" height="14" x="6.67" fill="#FFFFFF" />
          <rect width="6.67" height="14" x="13.33" fill="#FF883E" />
        </>
      );
    case 'BE':
      return (
        <>
          <rect width="6.67" height="14" x="0" fill="#1F1F1F" />
          <rect width="6.67" height="14" x="6.67" fill="#FAE042" />
          <rect width="6.67" height="14" x="13.33" fill="#ED2939" />
        </>
      );
    case 'RO':
    case 'MD':
      return (
        <>
          <rect width="6.67" height="14" x="0" fill="#002B7F" />
          <rect width="6.67" height="14" x="6.67" fill="#FCD116" />
          <rect width="6.67" height="14" x="13.33" fill="#CE1126" />
        </>
      );
    case 'PL':
      return (
        <>
          <rect width="20" height="7" y="0" fill="#FFFFFF" />
          <rect width="20" height="7" y="7" fill="#DC143C" />
        </>
      );
    case 'UA':
      return (
        <>
          <rect width="20" height="7" y="0" fill="#005BBB" />
          <rect width="20" height="7" y="7" fill="#FFD500" />
        </>
      );
    case 'AT':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#ED2939" />
          <rect width="20" height="4.67" y="4.67" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="9.33" fill="#ED2939" />
        </>
      );
    case 'LV':
      return (
        <>
          <rect width="20" height="14" fill="#9E3039" />
          <rect width="20" height="3" y="5.5" fill="#FFFFFF" />
        </>
      );
    case 'LT':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#FDB913" />
          <rect width="20" height="4.67" y="4.67" fill="#006A44" />
          <rect width="20" height="4.67" y="9.33" fill="#C1272D" />
        </>
      );
    case 'EE':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#0072CE" />
          <rect width="20" height="4.67" y="4.67" fill="#1A1A1A" />
          <rect width="20" height="4.67" y="9.33" fill="#FFFFFF" />
        </>
      );
    case 'BG':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="4.67" fill="#00966E" />
          <rect width="20" height="4.67" y="9.33" fill="#D62612" />
        </>
      );
    case 'HU':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#CD2A3E" />
          <rect width="20" height="4.67" y="4.67" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="9.33" fill="#436F4D" />
        </>
      );
    case 'LU':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#EA141D" />
          <rect width="20" height="4.67" y="4.67" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="9.33" fill="#51ADDA" />
        </>
      );
    case 'RS':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#C6363C" />
          <rect width="20" height="4.67" y="4.67" fill="#0C4076" />
          <rect width="20" height="4.67" y="9.33" fill="#FFFFFF" />
        </>
      );
    case 'AM':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#D90012" />
          <rect width="20" height="4.67" y="4.67" fill="#0033A0" />
          <rect width="20" height="4.67" y="9.33" fill="#F2A800" />
        </>
      );
    case 'FI':
      return (
        <>
          <rect width="20" height="14" fill="#FFFFFF" />
          <rect width="20" height="3.2" y="5.4" fill="#003580" />
          <rect width="3.2" height="14" x="5.4" fill="#003580" />
        </>
      );
    case 'SE':
      return (
        <>
          <rect width="20" height="14" fill="#006AA7" />
          <rect width="20" height="2.6" y="5.7" fill="#FECC00" />
          <rect width="2.6" height="14" x="6" fill="#FECC00" />
        </>
      );
    case 'DK':
      return (
        <>
          <rect width="20" height="14" fill="#C60C30" />
          <rect width="20" height="2.4" y="5.8" fill="#FFFFFF" />
          <rect width="2.4" height="14" x="6" fill="#FFFFFF" />
        </>
      );
    case 'NO':
      return (
        <>
          <rect width="20" height="14" fill="#BA0C2F" />
          <rect width="20" height="3.4" y="5.3" fill="#FFFFFF" />
          <rect width="3.4" height="14" x="5.5" fill="#FFFFFF" />
          <rect width="20" height="1.8" y="6.1" fill="#00205B" />
          <rect width="1.8" height="14" x="6.3" fill="#00205B" />
        </>
      );
    case 'IS':
      return (
        <>
          <rect width="20" height="14" fill="#02529C" />
          <rect width="20" height="3.4" y="5.3" fill="#FFFFFF" />
          <rect width="3.4" height="14" x="5.5" fill="#FFFFFF" />
          <rect width="20" height="1.8" y="6.1" fill="#DC1E35" />
          <rect width="1.8" height="14" x="6.3" fill="#DC1E35" />
        </>
      );
    case 'CH':
      return (
        <>
          <rect width="20" height="14" fill="#D52B1E" />
          <rect width="3" height="8" x="8.5" y="3" fill="#FFFFFF" />
          <rect width="8" height="3" x="6" y="5.5" fill="#FFFFFF" />
        </>
      );
    case 'CZ':
      return (
        <>
          <rect width="20" height="7" y="0" fill="#FFFFFF" />
          <rect width="20" height="7" y="7" fill="#D7141A" />
          <polygon points="0,0 10,7 0,14" fill="#11457E" />
        </>
      );
    case 'GB':
      return (
        <>
          <rect width="20" height="14" fill="#012169" />
          <path d="M0 0L20 14M20 0L0 14" stroke="#FFFFFF" strokeWidth="2.8" />
          <path d="M0 0L20 14M20 0L0 14" stroke="#C8102E" strokeWidth="1.2" />
          <rect width="20" height="4" y="5" fill="#FFFFFF" />
          <rect width="4" height="14" x="8" fill="#FFFFFF" />
          <rect width="20" height="2.4" y="5.8" fill="#C8102E" />
          <rect width="2.4" height="14" x="8.8" fill="#C8102E" />
        </>
      );
    case 'US':
      return (
        <>
          <rect width="20" height="14" fill="#FFFFFF" />
          <rect width="20" height="2" y="0" fill="#B22234" />
          <rect width="20" height="2" y="4" fill="#B22234" />
          <rect width="20" height="2" y="8" fill="#B22234" />
          <rect width="20" height="2" y="12" fill="#B22234" />
          <rect width="9" height="8" fill="#3C3B6E" />
          <circle cx="2.5" cy="2.5" r="0.7" fill="#FFFFFF" />
          <circle cx="5.2" cy="2.5" r="0.7" fill="#FFFFFF" />
          <circle cx="3.8" cy="4.8" r="0.7" fill="#FFFFFF" />
          <circle cx="6.7" cy="4.8" r="0.7" fill="#FFFFFF" />
        </>
      );
    case 'CA':
      return (
        <>
          <rect width="5" height="14" x="0" fill="#D52B1E" />
          <rect width="10" height="14" x="5" fill="#FFFFFF" />
          <rect width="5" height="14" x="15" fill="#D52B1E" />
          <circle cx="10" cy="7" r="2.3" fill="#D52B1E" />
        </>
      );
    case 'JP':
      return (
        <>
          <rect width="20" height="14" fill="#FFFFFF" />
          <circle cx="10" cy="7" r="3.8" fill="#BC002D" />
        </>
      );
    case 'TR':
      return (
        <>
          <rect width="20" height="14" fill="#E30A17" />
          <circle cx="8.5" cy="7" r="3.6" fill="#FFFFFF" />
          <circle cx="9.6" cy="7" r="2.9" fill="#E30A17" />
          <polygon points="13.5,5.3 14,6.6 15.3,6.6 14.2,7.4 14.6,8.7 13.5,7.9 12.4,8.7 12.8,7.4 11.7,6.6 13,6.6" fill="#FFFFFF" />
        </>
      );
    case 'ES':
      return (
        <>
          <rect width="20" height="3.5" y="0" fill="#AA151B" />
          <rect width="20" height="7" y="3.5" fill="#F1BF00" />
          <rect width="20" height="3.5" y="10.5" fill="#AA151B" />
        </>
      );
    case 'PT':
      return (
        <>
          <rect width="8" height="14" x="0" fill="#006600" />
          <rect width="12" height="14" x="8" fill="#FF0000" />
          <circle cx="8" cy="7" r="2.5" fill="#FFCC00" />
        </>
      );
    case 'GR':
      return (
        <>
          <rect width="20" height="14" fill="#FFFFFF" />
          <rect width="20" height="2" y="0" fill="#0D5EAF" />
          <rect width="20" height="2" y="4" fill="#0D5EAF" />
          <rect width="20" height="2" y="8" fill="#0D5EAF" />
          <rect width="20" height="2" y="12" fill="#0D5EAF" />
          <rect width="8" height="8" fill="#0D5EAF" />
          <rect width="8" height="1.8" y="3.1" fill="#FFFFFF" />
          <rect width="1.8" height="8" x="3.1" fill="#FFFFFF" />
        </>
      );
    case 'KZ':
      return (
        <>
          <rect width="20" height="14" fill="#00AFCA" />
          <circle cx="10" cy="7" r="2.8" fill="#FEC50C" />
        </>
      );
    case 'BY':
      return (
        <>
          <rect width="20" height="9.3" y="0" fill="#C8313E" />
          <rect width="20" height="4.7" y="9.3" fill="#4AA657" />
          <rect width="2.8" height="14" x="0" fill="#FFFFFF" />
        </>
      );
    case 'GE':
      return (
        <>
          <rect width="20" height="14" fill="#FFFFFF" />
          <rect width="20" height="2.8" y="5.6" fill="#FF0000" />
          <rect width="2.8" height="14" x="8.6" fill="#FF0000" />
        </>
      );
    case 'AE':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#00732F" />
          <rect width="20" height="4.67" y="4.67" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="9.33" fill="#1F1F1F" />
          <rect width="5" height="14" x="0" fill="#FF0000" />
        </>
      );
    case 'IL':
      return (
        <>
          <rect width="20" height="14" fill="#FFFFFF" />
          <rect width="20" height="2" y="1.8" fill="#0038B8" />
          <rect width="20" height="2" y="10.2" fill="#0038B8" />
          <circle cx="10" cy="7" r="2" fill="none" stroke="#0038B8" strokeWidth="1" />
        </>
      );
    case 'SG':
      return (
        <>
          <rect width="20" height="7" y="0" fill="#EF3340" />
          <rect width="20" height="7" y="7" fill="#FFFFFF" />
          <circle cx="5.2" cy="3.6" r="2" fill="#FFFFFF" />
          <circle cx="6" cy="3.6" r="1.6" fill="#EF3340" />
        </>
      );
    case 'HK':
      return (
        <>
          <rect width="20" height="14" fill="#DE2910" />
          <circle cx="10" cy="7" r="2.7" fill="none" stroke="#FFFFFF" strokeWidth="1.2" />
        </>
      );
    case 'KR':
      return (
        <>
          <rect width="20" height="14" fill="#FFFFFF" />
          <circle cx="10" cy="7" r="3.4" fill="#C60C30" />
          <path d="M6.6 7a3.4 3.4 0 0 0 6.8 0z" fill="#003478" />
        </>
      );
    case 'IN':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#FF9933" />
          <rect width="20" height="4.67" y="4.67" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="9.33" fill="#138808" />
          <circle cx="10" cy="7" r="1.6" fill="#000080" />
        </>
      );
    case 'BR':
      return (
        <>
          <rect width="20" height="14" fill="#009B3A" />
          <polygon points="10,2 18,7 10,12 2,7" fill="#FEDF00" />
          <circle cx="10" cy="7" r="2.6" fill="#002776" />
        </>
      );
    case 'AU':
      return (
        <>
          <rect width="20" height="14" fill="#00008B" />
          <rect width="9" height="7" fill="#012169" />
          <path d="M0 0L9 7M9 0L0 7" stroke="#FFFFFF" strokeWidth="1.2" />
          <rect width="9" height="1.6" y="2.7" fill="#C8102E" />
          <rect width="1.6" height="7" x="3.7" fill="#C8102E" />
          <circle cx="14.8" cy="4.2" r="0.8" fill="#FFFFFF" />
          <circle cx="16.5" cy="7.2" r="0.8" fill="#FFFFFF" />
          <circle cx="14.5" cy="10.2" r="0.8" fill="#FFFFFF" />
        </>
      );
    case 'CY':
      return (
        <>
          <rect width="20" height="14" fill="#FFFFFF" />
          <ellipse cx="10" cy="6.6" rx="4.2" ry="2.2" fill="#D57800" />
          <rect width="6" height="1" x="7" y="10.2" fill="#4E5B31" />
        </>
      );
    case 'SK':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="4.67" fill="#0B4EA2" />
          <rect width="20" height="4.67" y="9.33" fill="#EE1C25" />
        </>
      );
    case 'SI':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="4.67" fill="#005CE6" />
          <rect width="20" height="4.67" y="9.33" fill="#ED1C24" />
        </>
      );
    case 'HR':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#FF0000" />
          <rect width="20" height="4.67" y="4.67" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="9.33" fill="#171796" />
        </>
      );
    case 'VN':
      return (
        <>
          <rect width="20" height="14" fill="#DA251D" />
          <polygon points="10,3.2 11,6.2 14.2,6.2 11.6,8 12.6,11 10,9.1 7.4,11 8.4,8 5.8,6.2 9,6.2" fill="#FFFF00" />
        </>
      );
    case 'TH':
      return (
        <>
          <rect width="20" height="14" fill="#A51931" />
          <rect width="20" height="9.2" y="2.4" fill="#F4F5F8" />
          <rect width="20" height="4.8" y="4.6" fill="#2D2A4A" />
        </>
      );
    case 'ID':
      return (
        <>
          <rect width="20" height="7" y="0" fill="#FF0000" />
          <rect width="20" height="7" y="7" fill="#FFFFFF" />
        </>
      );
    case 'TW':
      return (
        <>
          <rect width="20" height="14" fill="#FE0000" />
          <rect width="10" height="7" fill="#000095" />
          <circle cx="5" cy="3.5" r="1.9" fill="#FFFFFF" />
        </>
      );
    case 'AL':
      return (
        <>
          <rect width="20" height="14" fill="#E41E20" />
          <circle cx="10" cy="7" r="2.8" fill="#111111" />
        </>
      );
    case 'MX':
      return (
        <>
          <rect width="6.67" height="14" x="0" fill="#006847" />
          <rect width="6.67" height="14" x="6.67" fill="#FFFFFF" />
          <rect width="6.67" height="14" x="13.33" fill="#CE1126" />
          <circle cx="10" cy="7" r="1.3" fill="#7D5A32" />
        </>
      );
    case 'AR':
      return (
        <>
          <rect width="20" height="4.67" y="0" fill="#74ACDF" />
          <rect width="20" height="4.67" y="4.67" fill="#FFFFFF" />
          <rect width="20" height="4.67" y="9.33" fill="#74ACDF" />
          <circle cx="10" cy="7" r="1.5" fill="#F6B40E" />
        </>
      );
    case 'NZ':
      return (
        <>
          <rect width="20" height="14" fill="#00247D" />
          <rect width="9" height="7" fill="#012169" />
          <rect width="9" height="1.6" y="2.7" fill="#CC142B" />
          <rect width="1.6" height="7" x="3.7" fill="#CC142B" />
          <circle cx="15" cy="4.2" r="0.9" fill="#CC142B" />
          <circle cx="16.4" cy="7.5" r="0.9" fill="#CC142B" />
          <circle cx="14.6" cy="10.2" r="0.9" fill="#CC142B" />
        </>
      );
    case 'ZA':
      return (
        <>
          <rect width="20" height="7" y="0" fill="#E03C31" />
          <rect width="20" height="7" y="7" fill="#001489" />
          <polygon points="0,0 10,7 0,14" fill="#007749" />
        </>
      );
    default:
      return null;
  }
}

interface CountryFlagProps {
  code: string | null;
  size?: number;
}

export function CountryFlag({ code, size = 20 }: CountryFlagProps) {
  const height = Math.round(size * 0.7);

  if (!code) {
    return (
      <span
        className="flag-slot"
        style={{ width: size, height }}
        aria-hidden="true"
      >
        <Globe size={Math.max(11, height - 1)} strokeWidth={1.8} />
      </span>
    );
  }

  const graphic = renderFlagGraphic(code);
  if (!graphic) {
    return (
      <span
        className="flag-slot flag-code-fallback"
        style={{ width: size, height }}
        title={code}
      >
        {code}
      </span>
    );
  }

  return (
    <span
      className="flag-slot"
      style={{ width: size, height }}
      title={code}
    >
      <svg
        className="flag-svg"
        width={size}
        height={height}
        viewBox="0 0 20 14"
        preserveAspectRatio="xMidYMid slice"
        aria-hidden="true"
      >
        {graphic}
      </svg>
    </span>
  );
}
