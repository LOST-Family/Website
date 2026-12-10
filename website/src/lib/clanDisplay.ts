import type { GameType } from './auth';
import { badgeNameFromId } from './crUtils';

import banner3 from '../assets/Clans/Clash of Clans/Lost-X-3.png';
import banner4 from '../assets/Clans/Clash of Clans/Lost-X-4.png';
import banner5 from '../assets/Clans/Clash of Clans/Lost-X-5.png';
import banner6 from '../assets/Clans/Clash of Clans/Lost-X-6.png';
import banner7 from '../assets/Clans/Clash of Clans/Lost-X-7.png';
import bannerF2P from '../assets/Clans/Clash of Clans/Lost-X-f2p.png';
import bannerF2P2 from '../assets/Clans/Clash of Clans/Lost-X-f2p2.png';
import bannerGP from '../assets/Clans/Clash of Clans/Lost-X-gp.png';
import bannerAnthrazit from '../assets/Clans/Clash of Clans/Lost-X-anthrazit.png';
import bannerDefault from '../assets/Assets/banner-lost.png';

import bannerCR1 from '../assets/Clans/Clash Royale/Lost_1.png';
import bannerCR2 from '../assets/Clans/Clash Royale/Lost_2.png';
import bannerCR3 from '../assets/Clans/Clash Royale/Lost_3.png';
import bannerCR4 from '../assets/Clans/Clash Royale/Lost_4.png';
import bannerCR5 from '../assets/Clans/Clash Royale/Lost_5.png';
import bannerCRPass from '../assets/Clans/Clash Royale/Lost_f2p-pass.png';

export function getClanBanner(clanName: string, gameType?: GameType): string {
    const name = (clanName || '').toUpperCase();

    // Fuer Brawl Stars gibt es (noch) keine eigenen Banner. Ohne diesen Zweig
    // fiele ein Club namens "LOST Family 3" durch die Namensregeln unten und
    // bekaeme das Clash-of-Clans-Banner von LOST 3.
    if (gameType === 'bs') {
        return bannerDefault;
    }

    if (gameType === 'cr') {
        if (name === 'LOST') return bannerCR1;
        // Vor den Ziffern: "LOST F2P + Pass" enthaelt die 2 aus "F2P" und
        // bekam deshalb das Banner von LOST 2.
        if (name.includes('PASS')) return bannerCRPass;
        if (name.includes('4') || name.includes('IV')) return bannerCR4;
        if (name.includes('5') || name.includes('V')) return bannerCR5;
        if (name.includes('3') || name.includes('III')) return bannerCR3;
        if (name.includes('2') || name.includes('II')) return bannerCR2;
        return bannerDefault;
    }

    if (name.includes('F2P 2') || name.includes('F2P2')) return bannerF2P2;
    if (name.includes('F2P')) return bannerF2P;
    if (name.includes('GP')) return bannerGP;
    // LOST 8 (wieder offen seit 11/2026) traegt auf Discord Anthrazit
    // (Rolle "Anführer 8" #3d3a3f) – vor den Ziffern, falls je "VIII" kommt.
    if (name.includes('8') || name.includes('VIII')) return bannerAnthrazit;
    if (name.includes('7') || name.includes('VII')) return banner7;
    if (name.includes('6') || name.includes('VI')) return banner6;
    if (name.includes('4') || name.includes('IV')) return banner4;
    if (name.includes('5') || name.includes('V')) return banner5;
    if (name.includes('3') || name.includes('III')) return banner3;
    if (name.includes('ANTHRAZIT')) return bannerAnthrazit;
    return bannerDefault;
}

export function getClanColor(name: string, index: number): string {
    const n = (name || '').toUpperCase();
    // getClanColor bekommt kein gameType, hier stehen also beide Spiele
    // nebeneinander. "PASS" ist der Clash-Royale-Clan "LOST F2P + Pass" und
    // traegt die Rollenfarbe, die er auf Discord hat; "GP" ist der
    // Clash-of-Clans-Clan LOST GP und bleibt bei seinem Magenta.
    if (n.includes('PASS')) return '#be4d40';
    if (n.includes('GP')) return '#a5025a';
    if (n.includes('ANTHRAZIT')) return '#3d3a3f';
    if (n.includes('8') || n.includes('VIII')) return '#3d3a3f';

    if (n.includes('F2P 2') || n.includes('F2P2')) return '#05762b';
    if (n.includes('F2P')) return '#c90000';
    if (n.includes('7') || n.includes('VII')) return '#007076';
    // LOST 6 fuehrt seit dem 11.09.2026 das Magenta des geschlossenen LOST 8;
    // das Banner Lost-X-6.png ist im selben Zug umgefaerbt worden.
    if (n.includes('6') || n.includes('VI')) return '#d100c7';
    if (n.includes('4') || n.includes('IV')) return '#691a97';
    if (n.includes('5') || n.includes('V')) return '#024885';
    if (n.includes('3') || n.includes('III')) return '#c89e00';

    if (index === 1) return '#c90000';
    if (index === 2) return '#05762b';
    if (index === 3) return '#c89e00';
    if (index === 4) return '#691a97';
    if (index === 5) return '#024885';
    if (index === 6) return '#d100c7';
    if (index === 7) return '#007076';

    return '#c90000';
}

export function getClanBadgeUrl(clan: any): string | undefined {
    if (!clan) return undefined;
    if (clan.badgeId) {
        return `https://raw.githubusercontent.com/RoyaleAPI/cr-api-assets/master/badges/${badgeNameFromId(clan.badgeId)}.png`;
    }
    if (clan.badgeUrl) return clan.badgeUrl;
    if (clan.badgeUrls?.large) return clan.badgeUrls.large;
    if (clan.badgeUrls?.medium) return clan.badgeUrls.medium;
    if (clan.badgeUrls?.small) return clan.badgeUrls.small;
    return undefined;
}

// Supercell liefert jedes CoC-Wappen in drei Größen (/badges/70/, /200/, /512/).
// Die Listen zeigen es mit 32–44 px, geladen wurde aber die 512er (~240 KB je
// Wappen, ~2 MB auf der Startseite). Seitencheck 10.12.2026: kleine Datei als
// src, die 200er nur für hochauflösende Bildschirme über srcset.
const COC_WAPPEN = /^(https:\/\/api-assets\.clashofclans\.com\/badges\/)(?:70|200|512)(\/.+)$/;

export function wappenKlein(url: string | undefined | null): { src: string; srcset?: string } | undefined {
    if (!url) return undefined;
    const m = COC_WAPPEN.exec(url);
    if (!m) return { src: url };
    return { src: `${m[1]}70${m[2]}`, srcset: `${m[1]}70${m[2]} 70w, ${m[1]}200${m[2]} 200w` };
}
