<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import { passtZurSuche } from './suche';
    import Skelett from './Skelett.svelte';
    import { user, userOverride, hasRequiredRole } from './auth';
    import PlayerDetailModal from './PlayerDetailModal.svelte';
    import {
        ROLE_ORDER,
        getRoleDisplay,
        isRoleWrong,
        getPlayerName,
    } from './roleUtils';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;
    export let clanTag: string;
    export let backPath: string = '/bs/clans';

    const dispatch = createEventDispatcher<{ navigate: string }>();

    // Brawl Stars kennt keine Arenen, keine Spenden und keine Kriegssterne.
    // Deshalb eine eigene Seite statt einer Kopie der CR-Seite: dort waere die
    // Haelfte der Felder dauerhaft leer geblieben.
    interface Club {
        tag: string;
        name: string;
        description: string;
        type: string;
        badgeId: number;
        badgeUrls?: { large: string; medium: string; small: string };
        requiredTrophies: number;
        trophies: number;
        members: number;
        // aus dem Bot
        nameDB?: string;
        maxKickpoints?: number;
        kickpointsExpireAfterDays?: number;
        kickpointReasons?: Array<{ name: string; amount: number }>;
    }

    interface Player {
        tag: string;
        name: string;
        role: string;
        trophies: number;
        icon?: { id: number };
        nameDB?: string;
        userId?: string;
        isLinked?: boolean;
        nickname?: string;
        avatar?: string;
        global_name?: string;
        username?: string;
        totalKickpoints?: number;
        activeKickpointsCount?: number;
        activeKickpointsSum?: number;
        activeKickpoints?: any[];
        in_supercell?: boolean;
        in_upstream?: boolean;
        is_new?: boolean;
        is_left?: boolean;
        isHidden?: boolean;
        upstream_name?: string;
        upstream_role?: string;
    }

    let club: Club | null = null;
    let members: Player[] = [];
    let loading = true;
    let error: string | null = null;
    let searchQuery = '';
    let reiter: 'mitglieder' | 'top' | 'kickpunkte' = 'mitglieder';
    let selectedPlayer: Player | null = null;
    let playerDetailsLoading = false;

    function normalizeTag(tag: string | undefined | null): string {
        return (tag || '').trim().replace(/^#/, '').toUpperCase();
    }

    $: viewerIsInClub = !!(
        $user &&
        members.some((m) =>
            ($user.linked_bs_players || []).some(
                (linkedTag: string) =>
                    normalizeTag(linkedTag) === normalizeTag(m.tag),
            ),
        )
    );
    $: viewerIsCoLeader = !!(
        $user &&
        members.some(
            (m) =>
                ($user.linked_bs_players || []).some(
                    (linkedTag: string) =>
                        normalizeTag(linkedTag) === normalizeTag(m.tag),
                ) &&
                ['president', 'vicePresident', 'leader', 'coLeader'].includes(
                    m.role,
                ),
        )
    );
    $: hasPrivilegedAccess = !!(
        $user?.is_admin ||
        viewerIsCoLeader ||
        ($userOverride && hasRequiredRole($user?.highest_role, 'COLEADER'))
    );
    $: hasKickpointAccess = !!(hasPrivilegedAccess || viewerIsInClub);

    function toNumber(value: number | string | undefined): number {
        if (typeof value === 'number') return value;
        if (typeof value === 'string') {
            const parsed = Number(value);
            return Number.isFinite(parsed) ? parsed : 0;
        }
        return 0;
    }

    function getActiveKickpointSum(member: Player): number {
        if (member.activeKickpointsSum !== undefined) {
            return toNumber(member.activeKickpointsSum);
        }
        return (member.activeKickpoints || []).reduce(
            (sum, kp) => sum + toNumber(kp?.amount),
            0,
        );
    }

    function isAtKickpointLimit(member: Player): boolean {
        const max = toNumber(club?.maxKickpoints);
        return max > 0 && getActiveKickpointSum(member) >= max;
    }

    /**
     * Das Wappen kommt von Brawlify — Supercell liefert fuer Brawl Stars nur
     * die Nummer, keine Adresse. Das Backend setzt daraus schon eine
     * badgeUrls-Struktur zusammen; hier steht nur der Rueckfall.
     */
    function badgeUrl(c: Club | null): string {
        if (!c) return '';
        return (
            c.badgeUrls?.large ||
            (c.badgeId
                ? `https://cdn.brawlify.com/club-badges/regular/${c.badgeId}.png`
                : '')
        );
    }

    function icon(id: number | undefined): string {
        return id
            ? `https://cdn.brawlify.com/profile-icons/regular/${id}.png`
            : '';
    }

    function hideOnError(event: Event) {
        (event.currentTarget as HTMLImageElement).style.display = 'none';
    }

    function clubTypeDisplay(type: string | undefined): string {
        switch (type) {
            case 'open':
                return 'Offen';
            case 'inviteOnly':
                return 'Nur auf Einladung';
            case 'closed':
                return 'Geschlossen';
            default:
                return type || 'Unbekannt';
        }
    }

    async function fetchClubData() {
        loading = true;
        error = null;
        try {
            const encodedTag = encodeURIComponent(clanTag);
            // Club und Mitglieder gleichzeitig anfragen (vorher nacheinander, Lauf ui-gefuehl)
            const mitgliederAnfrage = fetch(
                `${apiBaseUrl}/api/bs/clans/${encodedTag}/members`,
                { credentials: 'include' },
            );
            mitgliederAnfrage.catch(() => {});
            const clubRes = await fetch(
                `${apiBaseUrl}/api/bs/clans/${encodedTag}`,
                { credentials: 'include' },
            );
            if (!clubRes.ok) throw new Error('Club nicht gefunden');
            club = await clubRes.json();

            const membersRes = await mitgliederAnfrage;
            if (!membersRes.ok)
                throw new Error('Mitglieder konnten nicht geladen werden');
            const membersData = await membersRes.json();
            members = Array.isArray(membersData) ? membersData : [];

            members.sort((a, b) => {
                const rA = ROLE_ORDER[a.role] || 99;
                const rB = ROLE_ORDER[b.role] || 99;
                if (rA !== rB) return rA - rB;
                return (b.trophies || 0) - (a.trophies || 0);
            });
        } catch (e) {
            error = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            loading = false;
        }
    }

    // Zählt jede Auswahl: kommen Details an, nachdem das Fenster zu ist oder ein anderer
    // Spieler gewählt wurde, werden sie verworfen (das Fenster ist jetzt schon beim Laden offen).
    let auswahlNr = 0;

    async function selectPlayer(player: Player) {
        const nr = ++auswahlNr;
        selectedPlayer = player;
        playerDetailsLoading = true;
        try {
            const encodedTag = encodeURIComponent(player.tag);
            const [res, kpRes, idRes] = await Promise.all([
                fetch(`${apiBaseUrl}/api/bs/players/${encodedTag}`, {
                    credentials: 'include',
                }),
                fetch(
                    `${apiBaseUrl}/api/bs/players/${encodedTag}/kickpoints/details`,
                    { credentials: 'include' },
                ),
                fetch(`${apiBaseUrl}/api/bs/players/${encodedTag}/identity`, {
                    credentials: 'include',
                }),
            ]);

            const detailed = res.ok ? await res.json() : {};
            const kickpoints = kpRes.ok ? await kpRes.json() : [];
            const identity = idRes.ok ? await idRes.json() : {};

            if (nr !== auswahlNr || !selectedPlayer) return;
            selectedPlayer = {
                ...player,
                ...detailed,
                ...identity,
                activeKickpoints: kickpoints,
            };
        } catch (e) {
            console.error('Spielerdetails konnten nicht geladen werden:', e);
        } finally {
            if (nr === auswahlNr) playerDetailsLoading = false;
        }
    }

    $: if (clanTag) {
        fetchClubData();
    }

    $: topByTrophies = [...members]
        .sort((a, b) => (b.trophies || 0) - (a.trophies || 0))
        .slice(0, 3);

    $: filteredMembers = members
        .filter((m) => !m.is_new && !m.isHidden)
        .filter((m) => passtZurSuche(getPlayerName(m), m.tag, searchQuery));

    // Nur der Bot weiss, wer eigentlich welchen Rang haben sollte. Weicht der
    // Rang im Spiel davon ab, faellt das hier auf.
    function rangFalsch(m: Player): boolean {
        return isRoleWrong(m.role, m.upstream_role, false);
    }
</script>

<div class="club-detail-page">
    {#if loading}
        <!-- Platzhalter in der Form der Seite statt Kreisel (Lauf ui-gefuehl) -->
        <Skelett art="kopf" titel="Club wird geladen" />
        <div class="abschnitt"><Skelett anzahl={8} titel="Mitglieder werden geladen" /></div>
    {:else if error}
        <section class="seitenkopf">
            <h1 class="d">Club nicht <span class="eis">verfügbar</span></h1>
            <p class="neben">{error}</p>
        </section>
        <div class="abschnitt">
            <button class="knopf" on:click={fetchClubData}>Erneut versuchen</button>
            <button class="knopf zweit" on:click={() => dispatch('navigate', backPath.slice(1))}>Zurück</button>
        </div>
    {:else if club}
        <section class="seitenkopf kopf-club">
            <div class="titel">
                {#if badgeUrl(club)}
                    <img class="wappen" src={badgeUrl(club)} alt="" on:error={hideOnError} />
                {/if}
                <h1 class="d">{club.nameDB || club.name}<br /><span class="eis">Club</span></h1>
            </div>
            <div class="neben">
                <button class="textlink zurueck" on:click={() => dispatch('navigate', backPath.slice(1))}>
                    ← {backPath === '/my-clans' ? 'Deine Clans' : backPath === '/admin/clans' ? 'Clan Admin' : 'Alle Clubs'}
                </button>
                <span class="mono">{club.tag}</span>
                {#if club.description}
                    <p class="beschreibung">{club.description}</p>
                {/if}
            </div>
        </section>

        <section class="kennzahlen">
            <div><b>{(club.trophies || 0).toLocaleString('de-DE')}</b><span>Trophäen gesamt</span></div>
            <div><b>{(club.requiredTrophies || 0).toLocaleString('de-DE')}</b><span>Benötigte Trophäen</span></div>
            <div><b>{members.length} / 30</b><span>Mitglieder</span></div>
            <div><b class="text">{clubTypeDisplay(club.type)}</b><span>Beitritt</span></div>
        </section>

        <div class="reiter viele" role="tablist">
            <button role="tab" aria-selected={reiter === 'mitglieder'} class:aktiv={reiter === 'mitglieder'} on:click={() => (reiter = 'mitglieder')}>Mitglieder</button>
            <button role="tab" aria-selected={reiter === 'top'} class:aktiv={reiter === 'top'} on:click={() => (reiter = 'top')}>Meiste Trophäen</button>
            {#if hasPrivilegedAccess && (club.maxKickpoints || club.kickpointReasons?.length)}
                <button role="tab" aria-selected={reiter === 'kickpunkte'} class:aktiv={reiter === 'kickpunkte'} on:click={() => (reiter = 'kickpunkte')}>Kickpunkte</button>
            {/if}
        </div>

        {#if reiter === 'kickpunkte' && hasPrivilegedAccess && (club.maxKickpoints || club.kickpointReasons?.length)}
            <section class="bereich">
                {#if club.maxKickpoints || club.kickpointsExpireAfterDays}
                    <div class="kennzahlen eng">
                        {#if club.maxKickpoints}
                            <div><b>{club.maxKickpoints}</b><span>Grenze</span></div>
                        {/if}
                        {#if club.kickpointsExpireAfterDays}
                            <div><b>{club.kickpointsExpireAfterDays} Tage</b><span>Verfall nach</span></div>
                        {/if}
                    </div>
                {/if}
                {#if club.kickpointReasons?.length}
                    <div class="liste">
                        {#each [...club.kickpointReasons].sort((a, b) => b.amount - a.amount) as reason}
                            <div class="zeile kp-zeile">
                                <span>{reason.name}</span>
                                <span class="mono">+{reason.amount}</span>
                            </div>
                        {/each}
                    </div>
                {/if}
            </section>
        {:else if reiter === 'top'}
            <section class="bereich">
                <div class="liste">
                    {#each topByTrophies as m, i}
                        <div class="zeile kp-zeile">
                            <span><span class="mono leise platz">{i + 1}.</span> {getPlayerName(m)}</span>
                            <span class="mono">{(m.trophies || 0).toLocaleString('de-DE')}</span>
                        </div>
                    {:else}
                        <p class="hinweis">Keine Mitglieder.</p>
                    {/each}
                </div>
            </section>
        {:else}
            <section class="bereich">
                <div class="werkzeug">
                    <h2 class="titel-m">{filteredMembers.length} Mitglieder</h2>
                    <label class="suchfeld">
                        <span class="such-etikett">Mitglieder suchen</span>
                        <input class="suche" type="search" placeholder="Name oder Tag, z. B. #2PQ…" autocomplete="off" bind:value={searchQuery} />
                    </label>
                </div>

                <div class="liste mitglieder">
                    {#each filteredMembers as member (member.tag)}
                        <button
                            class="zeile mitglied"
                            class:limit={hasKickpointAccess && isAtKickpointLimit(member)}
                            class:kp={hasKickpointAccess}
                            on:click={() => selectPlayer(member)}
                        >
                            {#if icon(member.icon?.id)}
                                <img class="symbol" src={icon(member.icon?.id)} alt="" on:error={hideOnError} />
                            {:else}
                                <span class="symbol"></span>
                            {/if}
                            <span class="wer">
                                <span class="name">
                                    {getPlayerName(member)}
                                    {#if member.isLinked || member.userId}
                                        <span class="verknuepft-punkt" title="Mit Discord verknüpft" aria-label="Mit Discord verknüpft"></span>
                                    {/if}
                                </span>
                                <span class="tag mono leise">{member.tag}</span>
                            </span>
                            <span class="rolle" class:falsch={rangFalsch(member)}>
                                {getRoleDisplay(member.role, 'bs')}
                                {#if rangFalsch(member)}
                                    <span class="abw">Beim Bot: {getRoleDisplay(member.upstream_role || '', 'bs')}</span>
                                {/if}
                            </span>
                            {#if hasKickpointAccess}
                                <span class="mono leise kpzahl" class:rot={isAtKickpointLimit(member)}>{getActiveKickpointSum(member)} KP</span>
                            {/if}
                            <span class="mono troph">{(member.trophies || 0).toLocaleString('de-DE')}</span>
                        </button>
                    {:else}
                        {#if searchQuery.trim()}
                            <p class="hinweis">Niemand passt zu „{searchQuery.trim()}“. Name oder Tag (mit oder ohne #) genügen – auch Teile davon.</p>
                        {:else}
                            <p class="hinweis">In diesem Club ist gerade niemand eingetragen.</p>
                        {/if}
                    {/each}
                </div>
            </section>
        {/if}
    {/if}
</div>

<PlayerDetailModal
    isOpen={!!selectedPlayer}
        laedt={playerDetailsLoading}
    player={selectedPlayer}
    gameType="bs"
    {theme}
    onClose={() => (selectedPlayer = null)}
    {hasKickpointAccess}
    isAdmin={$user?.is_admin}
    onNavigateToProfile={(userId) => dispatch('navigate', `profile/${userId}`)}
/>

<style>
    .club-detail-page {
        color: var(--text);
    }
    .abschnitt {
        display: flex;
        gap: 12px;
        flex-wrap: wrap;
    }
    .kopf-club .titel {
        grid-column: 1 / 9;
        display: flex;
        align-items: center;
        gap: 24px;
    }
    .kopf-club .titel h1 {
        grid-column: auto;
        overflow-wrap: anywhere;
    }
    .wappen {
        width: 72px;
        height: 72px;
        object-fit: contain;
        flex: none;
    }
    .kopf-club .neben {
        display: flex;
        flex-direction: column;
        gap: 8px;
    }
    .beschreibung {
        margin: 0;
        font-size: var(--t-s);
        white-space: pre-wrap;
        max-width: 48ch;
    }
    .kennzahlen {
        display: grid;
        grid-template-columns: repeat(4, 1fr);
        gap: 24px;
        padding: 32px var(--rand);
        border-bottom: 1px solid var(--linie);
    }
    .kennzahlen.eng {
        grid-template-columns: repeat(2, minmax(0, 220px));
        padding: 0 0 24px;
        border: 0;
    }
    .kennzahlen b {
        display: block;
        font-family: Mono, monospace;
        font-weight: 400;
        font-size: var(--t-zahl);
        line-height: 1.05;
        letter-spacing: -0.02em;
    }
    .kennzahlen b.text {
        font-family: inherit;
        font-weight: 600;
    }
    .kennzahlen span {
        font-size: var(--t-s);
        color: var(--leise);
    }
    .bereich {
        padding: 32px var(--rand) 64px;
    }
    .werkzeug {
        display: flex;
        justify-content: space-between;
        align-items: center;
        gap: 16px;
        flex-wrap: wrap;
        margin-bottom: 16px;
    }
    .titel-m {
        margin: 0;
        font-size: var(--t-xl);
        font-weight: 600;
        letter-spacing: -0.02em;
    }
    .suche {
        background: none;
        border: 0;
        border-bottom: 1px solid var(--rahmen);
        color: var(--text);
        font: inherit;
        min-height: 44px;
        min-width: 240px;
        padding: 4px 0;
    }
    /* Beschriftung über dem Feld statt nur Platzhalter (DESIGN.md Bedien-Regeln) */
    .suchfeld {
        display: grid;
        gap: 2px;
    }
    .such-etikett {
        color: var(--leise);
        font-size: var(--t-s);
    }
    .suche:focus-visible {
        outline: none;
        border-color: var(--akzent);
    }
    .kp-zeile {
        grid-template-columns: minmax(0, 1fr) auto;
        cursor: default;
    }
    .platz {
        display: inline-block;
        min-width: 2.5ch;
    }
    .mitglieder .mitglied {
        grid-template-columns: 44px minmax(0, 1fr) 200px 64px 80px;
        width: 100%;
        text-align: left;
        color: inherit;
        cursor: pointer;
    }
    .mitglieder .mitglied:not(.kp) {
        grid-template-columns: 44px minmax(0, 1fr) 200px 80px;
    }
    .symbol {
        width: 44px;
        height: 44px;
        object-fit: contain;
    }
    .wer {
        min-width: 0;
    }
    .mitglied .name {
        font-size: var(--t-l);
        font-weight: 600;
        letter-spacing: -0.02em;
        line-height: 1.1;
        overflow-wrap: anywhere;
    }
    .verknuepft-punkt {
        display: inline-block;
        width: 6px;
        height: 6px;
        border-radius: 50%;
        background: var(--eis);
        margin-left: 6px;
        vertical-align: middle;
    }
    .rolle {
        font-size: var(--t-s);
        color: var(--leise);
    }
    .rolle.falsch {
        color: var(--text);
    }
    .zurueck {
        align-self: flex-start;
        color: var(--leise);
        padding: 0;
    }
    .rolle .abw {
        display: block;
        color: var(--eis);
    }
    .mitglied .troph,
    .mitglied .kpzahl {
        text-align: right;
    }
    .kpzahl.rot {
        color: #ffb4a8;
    }
    .mitglied.limit {
        box-shadow: inset 2px 0 0 #ff8a7a;
    }
    :global(.mitglieder .zeile:hover) {
        background: rgba(255, 255, 255, 0.04);
    }

    @media (max-width: 760px) {
        .kopf-club .titel {
            grid-column: 1 / -1;
        }
        .kennzahlen {
            grid-template-columns: 1fr 1fr;
            gap: 16px;
        }
        .kennzahlen b {
            font-size: 1.5rem;
        }
        .kennzahlen b.text {
            font-size: 1.25rem;
        }
        .mitglieder .mitglied,
        .mitglieder .mitglied:not(.kp) {
            grid-template-columns: 44px minmax(0, 1fr) auto;
            gap: 4px 12px;
        }
        .mitglied .rolle {
            grid-column: 2 / 3;
            grid-row: 2;
        }
        .mitglied .kpzahl {
            grid-column: 3;
            grid-row: 2;
        }
        .mitglied .troph {
            grid-column: 3;
            grid-row: 1;
        }
        .suche,
        .suchfeld {
            width: 100%;
        }
    }
</style>
