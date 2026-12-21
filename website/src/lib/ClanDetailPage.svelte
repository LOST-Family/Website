<script lang="ts">
    import { onMount, createEventDispatcher } from 'svelte';
    import Skelett from './Skelett.svelte';
    import { passtZurSuche } from './suche';
    import { user, userOverride, hasRequiredRole } from './auth';
    import PlayerDetailModal from './PlayerDetailModal.svelte';
    import ListeningEventsSection from './ListeningEventsSection.svelte';
    import {
        ROLE_ORDER,
        getRoleDisplay,
        isRoleWrong,
        getPlayerName,
    } from './roleUtils';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;
    export let clanTag: string;
    export let backPath: string = '/coc/clans';

    const dispatch = createEventDispatcher<{
        navigate: string;
    }>();

    interface Clan {
        tag: string;
        name: string;
        type: string;
        description: string;
        location: { name: string };
        badgeUrls: { large: string; medium: string; small: string };
        clanLevel: number;
        clanPoints: number;
        clanVersusPoints: number;
        requiredTrophies: number;
        warFrequency: string;
        warWinstreak: number;
        warWins: number;
        warTies?: number;
        warLosses?: number;
        isWarLogPublic: boolean;
        members: number;
        chatLanguage?: { name: string };
        maxKickpoints?: number;
        kickpointsExpireAfterDays?: number;
        kickpointReasons?: Array<{ name: string; amount: number }>;
    }

    interface Player {
        tag: string;
        name: string;
        role: string;
        townHallLevel: number;
        expLevel: number;
        // Kommen aus der CoC-API und wurden hier benutzt, ohne je deklariert
        // zu sein — trophies beim Sortieren, warStars beim Zusammenfuehren.
        trophies?: number;
        warStars?: number;
        league?: {
            iconUrls: { large?: string; medium: string; small: string };
            name: string;
        };
        leagueTier?: {
            iconUrls: { large: string; small: string };
            name: string;
        };
        heroes?: any[];
        // Alliance/Upstream data (if unfiltered)
        userId?: string;
        isLinked?: boolean;
        discordId?: string;
        nickname?: string;
        global_name?: string;
        username?: string;
        avatar?: string;
        totalKickpoints?: number;
        activeKickpointsCount?: number;
        activeKickpointsSum?: number;
        activeKickpoints?: any[];
        linked_players?: string[]; // If we fetch full user profile
        // Mixed API Data
        in_supercell?: boolean;
        in_upstream?: boolean;
        is_diff?: boolean;
        is_new?: boolean;
        is_left?: boolean;
        is_dirty?: boolean;
        isHidden?: boolean;
        upstream_name?: string;
        upstream_role?: string;
        upstream_expLevel?: number;
    }

    interface KickpointCarrier {
        activeKickpointsSum?: number | string;
        activeKickpointsCount?: number | string;
        activeKickpoints?: Array<{ amount?: number | string }>;
    }

    let clan: Clan | null = null;
    let clanConfig: any = null;
    let members: Player[] = [];
    let loading = true;
    let error: string | null = null;
    // Kopf steht, sobald der Clan da ist; die Mitgliederliste kann noch laden.
    let mitgliederLaden = true;
    let searchQuery = '';
    let reiter: 'mitglieder' | 'abweichungen' | 'regeln' | 'erinnerungen' =
        'mitglieder';
    let selectedPlayer: Player | null = null;
    let playerDetailsLoading = false;
    let playerOtherAccounts: any[] = [];
    let enrichedTags = new Set<string>();

    function normalizeTag(tag: string | undefined | null): string {
        return (tag || '').trim().replace(/^#/, '').toUpperCase();
    }

    $: viewerIsInClan = !!(
        $user &&
        members.some((m) =>
            ($user.linked_players || []).some(
                (linkedTag) => normalizeTag(linkedTag) === normalizeTag(m.tag),
            ),
        )
    );
    $: viewerIsCoLeader = !!(
        $user &&
        members.some(
            (m) =>
                ($user.linked_players || []).some(
                    (linkedTag) =>
                        normalizeTag(linkedTag) === normalizeTag(m.tag),
                ) &&
                (m.role === 'coLeader' || m.role === 'leader'),
        )
    );
    $: hasPrivilegedAccess = !!(
        $user?.is_admin ||
        viewerIsCoLeader ||
        ($userOverride && hasRequiredRole($user?.highest_role, 'COLEADER'))
    );
    $: hasKickpointAccess = !!(hasPrivilegedAccess || viewerIsInClan);

    function toNumber(value: number | string | undefined): number {
        if (typeof value === 'number') return value;
        if (typeof value === 'string') {
            const parsed = Number(value);
            return Number.isFinite(parsed) ? parsed : 0;
        }
        return 0;
    }

    function getActiveKickpointSum(member: KickpointCarrier): number {
        if (member.activeKickpointsSum !== undefined) {
            return toNumber(member.activeKickpointsSum);
        }

        return (member.activeKickpoints || []).reduce(
            (sum, kickpoint) => sum + toNumber(kickpoint.amount),
            0,
        );
    }

    function getActiveKickpointCount(member: KickpointCarrier): number {
        if (member.activeKickpointsCount !== undefined) {
            return toNumber(member.activeKickpointsCount);
        }

        return member.activeKickpoints?.length || 0;
    }

    function getClanMaxKickpoints(): number {
        return toNumber(clan?.maxKickpoints ?? clanConfig?.maxKickpoints);
    }

    function isAtKickpointLimit(member: {
        activeKickpointsSum?: number;
    }): boolean {
        const maxKickpoints = getClanMaxKickpoints();

        return (
            maxKickpoints > 0 && getActiveKickpointSum(member) >= maxKickpoints
        );
    }

    async function enrichMembers(toEnrich: Player[]) {
        const missing = toEnrich.filter(
            (p) =>
                (!p.name || p.name.startsWith('#')) && !enrichedTags.has(p.tag),
        );

        if (missing.length === 0) return;

        // Mark as enriched to avoid double fetching
        missing.forEach((p) => enrichedTags.add(p.tag));

        // Fetch in chunks of 5
        const chunkSize = 5;
        for (let i = 0; i < missing.length; i += chunkSize) {
            const chunk = missing.slice(i, i + chunkSize);
            const results = await Promise.all(
                chunk.map(async (p) => {
                    try {
                        const encodedTag = encodeURIComponent(p.tag);
                        const res = await fetch(
                            `${apiBaseUrl}/api/coc/players/${encodedTag}`,
                            { credentials: 'include' },
                        );
                        if (res.ok) {
                            return { tag: p.tag, detailed: await res.json() };
                        }
                    } catch (e) {
                        console.error(`Failed to fetch info for ${p.tag}`, e);
                    }
                    return null;
                }),
            );

            // Update members array in one go for this chunk
            const updates = results.filter(
                (r): r is { tag: string; detailed: any } => r !== null,
            );
            if (updates.length > 0) {
                members = members.map((m) => {
                    const update = updates.find((u) => u.tag === m.tag);
                    return update ? { ...m, ...update.detailed } : m;
                });
            }
        }
    }

    async function fetchClanData() {
        loading = true;
        mitgliederLaden = true;
        error = null;
        const encodedTag = encodeURIComponent(clanTag);
        // Clan, Einstellungen und Mitglieder gleichzeitig holen (vorher nacheinander – drei
        // Wartezeiten hintereinander). Der Kopf erscheint, sobald der Clan da ist.
        const clanAnfrage = fetch(`${apiBaseUrl}/api/coc/clans/${encodedTag}`, { credentials: 'include' });
        const configAnfrage = fetch(`${apiBaseUrl}/api/coc/clans/${encodedTag}/config`, { credentials: 'include' })
            .then((r) => (r.ok ? r.json() : null))
            .catch(() => null); // Gäste sehen keine Einstellungen
        const mitgliederAnfrage = fetch(`${apiBaseUrl}/api/coc/clans/${encodedTag}/members`, { credentials: 'include' });
        try {
            const clanRes = await clanAnfrage;
            if (!clanRes.ok) throw new Error('Clan nicht gefunden');
            clan = await clanRes.json();
            loading = false;

            clanConfig = await configAnfrage;

            const membersRes = await mitgliederAnfrage;
            if (!membersRes.ok)
                throw new Error('Mitglieder konnten nicht geladen werden');
            const membersData = await membersRes.json();
            const liste: Player[] = Array.isArray(membersData) ? membersData : [];

            // Sort members by presence, then role, then trophies
            liste.sort((a, b) => {
                // SC members first, then upstream-only
                if (a.in_supercell !== b.in_supercell) {
                    return a.in_supercell ? -1 : 1;
                }
                const rA = ROLE_ORDER[a.role] || 99;
                const rB = ROLE_ORDER[b.role] || 99;
                if (rA !== rB) return rA - rB;
                return (b.trophies || 0) - (a.trophies || 0);
            });
            members = liste;

            // Automatically enrich names for members who only have tags (like left members)
            enrichMembers(members);
        } catch (e) {
            error = e instanceof Error ? e.message : 'Unbekannter Fehler';
            // nicht abgeholte Antworten nicht als „unhandled rejection“ liegen lassen
            mitgliederAnfrage.catch(() => {});
        } finally {
            loading = false;
            mitgliederLaden = false;
        }
    }

    /// Kickpunkte des angezeigten Spielers frisch holen. Nach jeder Änderung
    /// nötig: die Liste kommt aus dem Bot, nicht aus der Antwort der Aktion,
    /// und die Summen hängen an der Verfallsfrist des Clans.
    async function kickpunkteNachladen(tag: string) {
        try {
            const res = await fetch(
                `${apiBaseUrl}/api/coc/players/${encodeURIComponent(tag)}/kickpoints/details`,
                { credentials: 'include' },
            );
            if (!res.ok) return;
            const liste = await res.json();
            const summe = (Array.isArray(liste) ? liste : []).reduce(
                (n: number, k: any) => n + toNumber(k.amount),
                0,
            );
            if (selectedPlayer && selectedPlayer.tag === tag) {
                selectedPlayer = {
                    ...selectedPlayer,
                    activeKickpoints: liste,
                    activeKickpointsSum: summe,
                    activeKickpointsCount: liste.length,
                };
            }
            // Die Kachel in der Mitgliederliste zeigt dieselbe Summe.
            members = members.map((m) =>
                m.tag === tag
                    ? {
                          ...m,
                          activeKickpoints: liste,
                          activeKickpointsSum: summe,
                          activeKickpointsCount: liste.length,
                      }
                    : m,
            );
        } catch {
            // Schlägt das Nachladen fehl, steht die Anzeige eben kurz auf dem
            // alten Stand — die Änderung selbst ist längst durch.
        }
    }

    /// Eine Kickpunkt-Aktion an den Bot geben. Alle drei Aktionen laufen durch
    /// dieselbe Weiterleitung; unterschiedlich ist nur der Körper.
    async function kickpunktAktion(
        aktion: 'add' | 'edit' | 'remove',
        koerper: Record<string, unknown>,
        tag: string,
    ): Promise<{ ok: boolean; text: string }> {
        try {
            const res = await fetch(
                `${apiBaseUrl}/api/coc/manage/kickpoints/${aktion}`,
                {
                    method: 'POST',
                    credentials: 'include',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify(koerper),
                },
            );
            let daten: any = null;
            try {
                daten = await res.json();
            } catch {
                // siehe rangAendern
            }
            if (!res.ok) {
                const grund =
                    daten?.error ?? daten?.message ?? `Fehlgeschlagen (${res.status})`;
                return { ok: false, text: verstaendlich(res.status, grund) };
            }
            await kickpunkteNachladen(tag);
            return {
                ok: true,
                text:
                    aktion === 'add'
                        ? 'Kickpunkt eingetragen.'
                        : aktion === 'edit'
                          ? 'Kickpunkt geändert.'
                          : 'Kickpunkt gelöscht.',
            };
        } catch {
            return {
                ok: false,
                text: 'Die Anfrage kam nicht durch — Verbindung prüfen und erneut versuchen.',
            };
        }
    }

    /// Die Antworten der Bots sind englisch und an Entwickler gerichtet. Was
    /// wiederkehrt, bekommt hier einen deutschen Satz; alles andere wird
    /// unverändert durchgereicht, damit keine Begründung verschluckt wird.
    function verstaendlich(status: number, grund: string): string {
        const g = grund.toLowerCase();
        if (g.includes('must be admin to assign leader'))
            return 'Einen Anführer ernennen darf nur ein Admin.';
        if (g.includes('must be admin or leader to assign'))
            return 'Einen Vize ernennen darf nur ein Admin oder der Anführer.';
        if (g.includes('must be admin to modify a leader'))
            return 'Den Rang eines Anführers ändern darf nur ein Admin.';
        if (g.includes('must be admin or leader to modify a coleader'))
            return 'Den Rang eines Vize ändern darf nur ein Admin oder der Anführer.';
        if (g.includes('insufficient permissions'))
            return 'Dazu fehlen dir die Rechte in diesem Clan — nötig ist Vize oder höher.';
        if (g.includes('player is not linked'))
            return 'Dieser Spieler ist mit keinem Discord-Konto verknüpft.';
        if (g.includes('player is not in a clan'))
            return 'Dieser Spieler steht in keinem Clan.';
        if (g.includes('invalid role'))
            return 'Diesen Rang gibt es nicht.';
        if (g.includes('clan config must be set first'))
            return 'Für diesen Clan sind noch keine Kickpunkt-Regeln hinterlegt — erst /clanconfig setzen.';
        if (g.includes('kickpoint not found'))
            return 'Diesen Kickpunkt gibt es nicht mehr — vermutlich hat ihn jemand anderes gerade gelöscht.';
        if (g.includes('invalid date format'))
            return 'Das Datum konnte nicht gelesen werden.';
        if (g.includes('player of this kickpoint is not in a clan'))
            return 'Der Spieler steht in keinem Clan — diesen Kickpunkt kann nur ein Admin anfassen.';
        if (g.includes('player not found or not in a clan'))
            return 'Dieser Spieler steht in keinem Clan.';
        if (status === 502 || status === 503)
            return 'Der Bot ist gerade nicht erreichbar. Bitte später erneut versuchen.';
        return grund;
    }

    /// Rang eines Mitglieds ändern. Die Website entscheidet hier nichts — sie
    /// schickt die Absicht an die Weiterleitung, und der Bot prüft, ob der
    /// Angemeldete das in genau diesem Clan darf. Seine Antwort wird
    /// unverändert angezeigt, auch die Ablehnung.
    async function rangAendern(
        spieler: Player,
        rolle: string,
    ): Promise<{ ok: boolean; text: string }> {
        try {
            const res = await fetch(`${apiBaseUrl}/api/coc/manage/members/edit`, {
                method: 'POST',
                credentials: 'include',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ playerTag: spieler.tag, role: rolle }),
            });

            let daten: any = null;
            try {
                daten = await res.json();
            } catch {
                // Der Bot antwortet immer mit JSON; bleibt es aus, ist etwas
                // auf dem Weg dorthin schiefgegangen.
            }

            if (!res.ok) {
                const grund =
                    daten?.error ?? daten?.message ?? `Fehlgeschlagen (${res.status})`;
                return { ok: false, text: verstaendlich(res.status, grund) };
            }

            // Erst nach dem Erfolg die Anzeige nachziehen. Der Rang kommt aus
            // der Mitgliederliste des Bots, nicht aus der Antwort.
            const vorher = spieler.role;
            members = members.map((m) =>
                m.tag === spieler.tag ? { ...m, role: rolle } : m,
            );
            if (selectedPlayer && selectedPlayer.tag === spieler.tag) {
                selectedPlayer = { ...selectedPlayer, role: rolle };
            }

            let text = `${getRoleDisplay(vorher)} → ${getRoleDisplay(rolle)} übernommen.`;
            const wechsel = daten?.roleChanges;
            if (Array.isArray(wechsel) && wechsel.length > 0) {
                const zu = wechsel.filter((w: any) => w.type === 'added').length;
                const weg = wechsel.filter((w: any) => w.type === 'removed').length;
                if (zu > 0) text += ' Die Ältesten-Rolle in Discord wurde vergeben.';
                if (weg > 0) text += ' Die Ältesten-Rolle in Discord wurde entzogen.';
            }
            return { ok: true, text };
        } catch (e: any) {
            // Netzwerkfehler tragen Meldungen wie „Failed to fetch", die
            // niemandem weiterhelfen.
            return {
                ok: false,
                text: 'Die Anfrage kam nicht durch — Verbindung prüfen und erneut versuchen.',
            };
        }
    }

    // Zählt jede Auswahl: kommen Details an, nachdem das Fenster zu ist oder ein anderer
    // Spieler gewählt wurde, werden sie verworfen (das Fenster ist jetzt schon beim Laden offen).
    let auswahlNr = 0;

    async function selectPlayer(player: Player) {
        const nr = ++auswahlNr;
        selectedPlayer = player;
        playerDetailsLoading = true;
        playerOtherAccounts = [];

        try {
            const encodedTag = encodeURIComponent(player.tag);

            // Parallel fetch of identity, kickpoints and full player data
            // This leverages the split API for better responsiveness
            const [res, kpRes, idRes] = await Promise.all([
                fetch(`${apiBaseUrl}/api/coc/players/${encodedTag}`, {
                    credentials: 'include',
                }),
                fetch(
                    `${apiBaseUrl}/api/coc/players/${encodedTag}/kickpoints/details`,
                    { credentials: 'include' },
                ),
                fetch(`${apiBaseUrl}/api/coc/players/${encodedTag}/identity`, {
                    credentials: 'include',
                }),
            ]);

            if (nr !== auswahlNr || !selectedPlayer) return;
            const detailedPlayer = res.ok ? await res.json() : {};
            const kickpoints = kpRes.ok ? await kpRes.json() : [];
            const identity = idRes.ok ? await idRes.json() : {};

            let updatedPlayer: Player = {
                ...player,
                ...detailedPlayer,
                ...identity,
                activeKickpoints: kickpoints,
                // Ensure we don't lose the side-loaded warStars/heroes if they weren't in the detailed fetch
                warStars: detailedPlayer.warStars ?? player.warStars,
                heroes: detailedPlayer.heroes ?? player.heroes,
            };

            // If the player has a userId, fetch their other accounts
            if (updatedPlayer.userId) {
                const userRes = await fetch(
                    `${apiBaseUrl}/api/users/${updatedPlayer.userId}`,
                    { credentials: 'include' },
                );
                if (userRes.ok) {
                    const userData = await userRes.json();
                    playerOtherAccounts = (
                        userData.playerAccounts || []
                    ).filter((acc: any) => acc.tag !== player.tag);

                    // Update with Discord info from the user fetch
                    updatedPlayer = {
                        ...updatedPlayer,
                        nickname:
                            userData.nickname ||
                            userData.global_name ||
                            userData.username,
                        avatar: userData.avatar || updatedPlayer.avatar,
                    };
                }
            }
            if (nr !== auswahlNr || !selectedPlayer) return;
            selectedPlayer = updatedPlayer;
        } catch (e) {
            console.error('Failed to fetch player details:', e);
        } finally {
            if (nr === auswahlNr) playerDetailsLoading = false;
        }
    }

    function closePlayerDetails() {
        selectedPlayer = null;
    }

    $: if (clanTag) {
        fetchClanData();
    }

    $: filteredMembers = members
        .filter((m) => m.in_supercell && !m.is_new && !m.isHidden) // Hide new & hidden members from main list, but show dirty ones.
        .filter((m) => passtZurSuche(m.name, m.tag, searchQuery));

    $: newMembers = members.filter((m) => m.is_new && !m.isHidden);
    $: leftMembers = members.filter((m) => m.is_left && !m.isHidden);
    $: changedMembers = members.filter((m) => m.is_dirty && !m.isHidden);
    $: hasDifferences =
        newMembers.length > 0 ||
        leftMembers.length > 0 ||
        changedMembers.length > 0;
    $: if (!hasDifferences && reiter === 'abweichungen') reiter = 'mitglieder';
    // Fällt ein Reiter weg (Ansicht-als gewechselt, Clan ohne Regeln), bliebe
    // der Inhalt sonst leer.
    $: if (reiter === 'erinnerungen' && !hasPrivilegedAccess) reiter = 'mitglieder';
    $: if (reiter === 'regeln' && clan && !clan.kickpointReasons?.length) reiter = 'mitglieder';
</script>

{#snippet mitgliedZeile(m: Player, mitAenderungen: boolean)}
    {@const liga =
        m.leagueTier?.iconUrls.large ||
        m.league?.iconUrls.large ||
        m.league?.iconUrls.medium ||
        m.league?.iconUrls.small}
    {@const rolleFalsch = isRoleWrong(m.role, m.upstream_role)}
    {@const namenAbweichung =
        !!m.upstream_name && m.upstream_name !== m.name}
    <div
        class="zeile mitglied"
        class:kp={isAtKickpointLimit(m)}
        on:click={() => selectPlayer(m)}
        on:keydown={(e) => e.key === 'Enter' && selectPlayer(m)}
        role="button"
        tabindex="0"
    >
        <span class="liga">
            {#if liga}
                <img src={liga} alt={m.leagueTier?.name || m.league?.name || ''} />
            {/if}
        </span>
        <span class="wer">
            <span class="name">
                {getPlayerName(m)}
                {#if namenAbweichung}
                    <span class="alt" title="Name laut Datenbank: {m.upstream_name}">({m.upstream_name})</span>
                {/if}
            </span>
            <span class="rolle" class:falsch={rolleFalsch}>
                {getRoleDisplay(m.role)}
                {#if rolleFalsch}
                    <span class="soll">beim Bot: {getRoleDisplay(m.upstream_role)}</span>
                {/if}
            </span>
        </span>
        <span class="mono tag leise" title={m.tag}>{m.tag}</span>
        <span class="mono th">RH {m.townHallLevel || '?'}</span>
        <span class="kpfeld">
            {#if hasKickpointAccess && isAtKickpointLimit(m)}
                <span
                    class="mono kpmarke"
                    title="{getActiveKickpointSum(m)} aktive Kickpunkte ({getActiveKickpointCount(m)} Einträge) – Limit erreicht"
                    >{getActiveKickpointSum(m)} KP</span
                >
            {/if}
        </span>
        {#if mitAenderungen}
            <span class="aenderungen">
                {#if namenAbweichung}
                    <span class="aend"
                        ><span class="leise">Name</span>
                        <b>{m.name}</b>
                        <s class="leise">{m.upstream_name}</s></span
                    >
                {/if}
                {#if rolleFalsch}
                    <span class="aend"
                        ><span class="leise">Rolle</span>
                        <b>{getRoleDisplay(m.role)}</b>
                        <s class="leise">{getRoleDisplay(m.upstream_role)}</s></span
                    >
                {/if}
                {#if m.upstream_expLevel && String(m.expLevel) !== String(m.upstream_expLevel)}
                    <span class="aend"
                        ><span class="leise">Level</span>
                        <b>{m.expLevel}</b>
                        <s class="leise">{m.upstream_expLevel}</s></span
                    >
                {/if}
            </span>
        {/if}
    </div>
{/snippet}

<div class="clan-detail-page">
    {#if loading}
        <!-- Zurück geht schon, der Rest als Platzhalter in der Form der Seite (Lauf ui-gefuehl) -->
        <button
            class="zurueck textlink"
            on:click={() =>
                dispatch(
                    'navigate',
                    backPath.startsWith('/') ? backPath.substring(1) : backPath,
                )}
        >
            <span aria-hidden="true">←</span>
            {#if backPath === '/my-clans'}Deine Clans{:else if backPath === '/admin/clans'}Clan-Verwaltung{:else}Alle Clans{/if}
        </button>
        <Skelett art="kopf" titel="Clan wird geladen" />
        <div class="inhalt"><Skelett anzahl={8} titel="Mitglieder werden geladen" /></div>
    {:else if error}
        <div class="rand-innen fehlerblock">
            <p class="fehler">{error}</p>
            <button class="knopf zweit klein" on:click={fetchClanData}
                >Erneut versuchen</button
            >
        </div>
    {:else if clan}
        {@const clanName = clan.name || ''}
        {@const vorn = clanName.includes(' ')
            ? clanName.slice(0, clanName.lastIndexOf(' '))
            : ''}
        {@const hinten = clanName.includes(' ')
            ? clanName.slice(clanName.lastIndexOf(' ') + 1)
            : clanName}
        <button
            class="zurueck textlink"
            on:click={() =>
                dispatch(
                    'navigate',
                    backPath.startsWith('/') ? backPath.substring(1) : backPath,
                )}
        >
            <span aria-hidden="true">←</span>
            {#if backPath === '/my-clans'}
                Deine Clans
            {:else if backPath === '/admin/clans'}
                Clan-Verwaltung
            {:else}
                Alle Clans
            {/if}
        </button>

        <section class="seitenkopf clankopf">
            <div class="titelzeile">
                {#if clan.badgeUrls?.large}
                    <img class="wappen" src={clan.badgeUrls.large} alt="" />
                {/if}
                <h1 class="d">
                    {#if vorn}{vorn}{' '}{/if}<span class="eis">{hinten}</span>
                </h1>
            </div>
            <div class="neben">
                <span class="mono leise">{clan.tag}</span>
                <p>{clan.description || 'Keine Beschreibung verfügbar.'}</p>
            </div>
            <dl class="kennzahlen">
                <div>
                    <dd class="mono">{clan.clanPoints?.toLocaleString('de-DE') ?? '0'}</dd>
                    <dt>Punkte</dt>
                </div>
                <div>
                    <dd class="mono">{clan.members ?? '0'}/50</dd>
                    <dt>Mitglieder</dt>
                </div>
                <div>
                    <dd class="mono">{clan.warWins ?? '0'}</dd>
                    <dt>Kriegssiege</dt>
                </div>
                <div>
                    <dd class="mono">{clan.warWinstreak ?? '0'}</dd>
                    <dt>Siegesserie</dt>
                </div>
            </dl>
            <dl class="eckdaten">
                <div>
                    <dt>Typ</dt>
                    <dd>
                        {clan.type === 'inviteOnly'
                            ? 'Auf Einladung'
                            : clan.type === 'open'
                              ? 'Offen'
                              : 'Geschlossen'}
                    </dd>
                </div>
                <div>
                    <dt>Standort</dt>
                    <dd>{clan.location?.name || 'Unbekannt'}</dd>
                </div>
                <div>
                    <dt>Sprache</dt>
                    <dd>{clan.chatLanguage?.name || 'Deutsch'}</dd>
                </div>
                <div>
                    <dt>Kriegsfrequenz</dt>
                    <dd>
                        {clan.warFrequency === 'always'
                            ? 'Immer'
                            : clan.warFrequency === 'never'
                              ? 'Nie'
                              : 'Regelmäßig'}
                    </dd>
                </div>
            </dl>
        </section>

        <nav class="reiter viele" aria-label="Bereiche">
            <button class:aktiv={reiter === 'mitglieder'} on:click={() => (reiter = 'mitglieder')}>
                Mitglieder <span class="mono zaehl">{filteredMembers.length}</span>
            </button>
            {#if hasDifferences}
                <button class:aktiv={reiter === 'abweichungen'} on:click={() => (reiter = 'abweichungen')}>
                    Abweichungen
                    <span class="mono zaehl warn">{leftMembers.length + newMembers.length + changedMembers.length}</span>
                </button>
            {/if}
            {#if clan.kickpointReasons && clan.kickpointReasons.length > 0}
                <button class:aktiv={reiter === 'regeln'} on:click={() => (reiter = 'regeln')}>
                    Kickpoint-Regeln
                </button>
            {/if}
            {#if hasPrivilegedAccess}
                <button class:aktiv={reiter === 'erinnerungen'} on:click={() => (reiter = 'erinnerungen')}>
                    Erinnerungen
                </button>
            {/if}
        </nav>

        <div class="inhalt">
            {#if reiter === 'mitglieder'}
                <div class="suche feld">
                    <label for="clan-suche">Mitglieder suchen</label>
                    <input
                        id="clan-suche"
                        type="text"
                        placeholder="Name oder Tag"
                        autocomplete="off"
                        bind:value={searchQuery}
                    />
                </div>
                <p class="unter anzahl">
                    {#if mitgliederLaden}{clan.members ?? '0'} Mitglieder{:else}{filteredMembers.length} von {clan.members ?? '0'} Mitgliedern{/if}
                </p>
                {#if mitgliederLaden}
                    <Skelett anzahl={Math.min(clan.members ?? 8, 8)} titel="Mitglieder werden geladen" />
                {:else}
                    <div class="liste">
                        {#each filteredMembers as member (member.tag)}
                            {@render mitgliedZeile(member, false)}
                        {:else}
                            {#if searchQuery.trim()}
                                <p class="hinweis">Niemand passt zu „{searchQuery.trim()}“. Name oder Tag (mit oder ohne #) genügen – auch Teile davon.</p>
                            {:else}
                                <p class="hinweis">In diesem Clan ist gerade niemand eingetragen.</p>
                            {/if}
                        {/each}
                    </div>
                {/if}
            {:else if reiter === 'abweichungen' && hasDifferences}
                {#if changedMembers.length > 0}
                    <h2 class="gruppe">
                        Im Clan, falsche Rolle oder Daten
                        <span class="mono leise">{changedMembers.length}</span>
                    </h2>
                    <div class="liste">
                        {#each changedMembers as m (m.tag)}
                            {@render mitgliedZeile(m, true)}
                        {/each}
                    </div>
                {/if}
                {#if leftMembers.length > 0}
                    <h2 class="gruppe">
                        Mitglied, ingame nicht im Clan
                        <span class="mono leise">{leftMembers.length}</span>
                    </h2>
                    <div class="liste">
                        {#each leftMembers as m (m.tag)}
                            {@render mitgliedZeile(m, false)}
                        {/each}
                    </div>
                {/if}
                {#if newMembers.length > 0}
                    <h2 class="gruppe">
                        Kein Mitglied, ingame im Clan
                        <span class="mono leise">{newMembers.length}</span>
                    </h2>
                    <div class="liste">
                        {#each newMembers as m (m.tag)}
                            {@render mitgliedZeile(m, false)}
                        {/each}
                    </div>
                {/if}
            {:else if reiter === 'regeln' && clan.kickpointReasons && clan.kickpointReasons.length > 0}
                <dl class="kennzahlen klein-kz">
                    {#if clan.maxKickpoints}
                        <div>
                            <dd class="mono">{clan.maxKickpoints}</dd>
                            <dt>Maximale Kickpoints</dt>
                        </div>
                    {/if}
                    {#if clan.kickpointsExpireAfterDays}
                        <div>
                            <dd class="mono">{clan.kickpointsExpireAfterDays}</dd>
                            <dt>Tage bis zum Verfall</dt>
                        </div>
                    {/if}
                </dl>
                <div class="liste regeln">
                    {#each [...clan.kickpointReasons].sort((a, b) => b.amount - a.amount) as reason}
                        <div class="zeile regel">
                            <span class="name">{reason.name}</span>
                            <span class="mono">+{reason.amount}</span>
                        </div>
                    {/each}
                </div>
            {:else if reiter === 'erinnerungen' && hasPrivilegedAccess}
                <!-- Automatische Erinnerungen. Sichtbar ab Vize: der Abschnitt
                     listet Kanalnamen des Discords und die Kickpunktregeln des
                     Clans, beides nichts für Gäste. -->
                <ListeningEventsSection
                    {apiBaseUrl}
                    {clanTag}
                    {theme}
                    canManage={hasPrivilegedAccess}
                    kickpointReasons={clanConfig?.kickpointReasons ??
                        clan?.kickpointReasons ??
                        []}
                />
            {/if}
        </div>
    {/if}

    <!-- Spieler-Details -->
    <PlayerDetailModal
        isOpen={!!selectedPlayer}
        laedt={playerDetailsLoading}
        player={selectedPlayer}
        gameType="coc"
        {theme}
        onClose={closePlayerDetails}
        otherAccounts={playerOtherAccounts}
        {hasKickpointAccess}
        isAdmin={$user?.is_admin}
        onNavigateToProfile={(userId) =>
            dispatch('navigate', `profile/${userId}`)}
        onSelectOtherAccount={selectPlayer}
        canManageRoles={hasPrivilegedAccess}
        onChangeRole={selectedPlayer
            ? (rolle) => rangAendern(selectedPlayer as Player, rolle)
            : null}
        canManageKickpoints={hasPrivilegedAccess}
        kickpointReasons={clanConfig?.kickpointReasons ??
            clan?.kickpointReasons ??
            []}
        onKickpointAction={selectedPlayer
            ? (aktion, koerper) =>
                  kickpunktAktion(
                      aktion,
                      { ...koerper, playerTag: (selectedPlayer as Player).tag },
                      (selectedPlayer as Player).tag,
                  )
            : null}
    />
</div>

<style>
    .clan-detail-page {
        padding-bottom: 96px;
    }
    .rand-innen {
        padding: 48px var(--rand);
    }
    .fehlerblock {
        max-width: 640px;
    }
    .zurueck {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        min-height: 44px;
        padding: 0 var(--rand);
        margin-top: 16px;
        color: var(--leise);
        font-size: var(--t-s);
    }
    .clankopf {
        padding-top: 24px;
        row-gap: 32px;
    }
    .titelzeile {
        grid-column: 1 / 9;
        display: flex;
        align-items: center;
        gap: 24px;
        min-width: 0;
    }
    .clankopf h1 {
        grid-column: auto;
        font-size: clamp(2.5rem, 6vw, 5rem);
        overflow-wrap: anywhere;
    }
    .wappen {
        width: clamp(72px, 9vw, 120px);
        height: auto;
        flex: none;
    }
    .clankopf .neben {
        grid-column: 9 / 13;
        font-size: var(--t-m);
        overflow-wrap: anywhere;
    }
    .clankopf .neben p {
        margin-top: 4px;
        line-height: 1.5;
    }
    dl {
        margin: 0;
    }
    .kennzahlen {
        grid-column: 1 / -1;
        display: grid;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        gap: 16px 24px;
    }
    .kennzahlen div {
        display: flex;
        flex-direction: column-reverse;
    }
    .kennzahlen dd {
        margin: 0;
        font-size: var(--t-zahl);
        line-height: 1.05;
        letter-spacing: -0.02em;
    }
    .kennzahlen dt {
        font-size: var(--t-s);
        color: var(--leise);
    }
    .klein-kz {
        margin-bottom: 24px;
    }
    .eckdaten {
        grid-column: 1 / -1;
        display: grid;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        gap: 12px 24px;
        padding-top: 24px;
        border-top: 1px solid var(--linie);
    }
    .eckdaten dt {
        font-size: var(--t-s);
        color: var(--leise);
    }
    .eckdaten dd {
        margin: 0;
        font-size: var(--t-m);
    }

    .reiter {
        margin-top: 0;
    }
    .zaehl {
        margin-left: 8px;
        color: var(--leise);
    }
    .zaehl.warn {
        color: #ffb4a8;
    }

    .inhalt {
        padding: 32px var(--rand) 0;
    }
    .suche {
        max-width: 480px;
        padding-top: 0;
    }
    .anzahl {
        margin: 12px 0 16px;
    }
    .gruppe {
        display: flex;
        align-items: baseline;
        gap: 12px;
        font-size: var(--t-l);
        font-weight: 600;
        letter-spacing: -0.02em;
        margin: 48px 0 16px;
    }
    .gruppe:first-child {
        margin-top: 0;
    }

    /* Mitgliederzeile */
    .mitglied {
        grid-template-columns: 40px minmax(0, 1.3fr) minmax(0, 1fr) 140px 64px 56px;
        gap: 16px;
        border-radius: 0;
        min-height: 56px;
        cursor: pointer;
    }
    .mitglied:hover,
    .mitglied:focus-visible {
        background: rgba(255, 255, 255, 0.04);
    }
    .liga img {
        width: 36px;
        height: 36px;
        object-fit: contain;
    }
    .liga {
        width: 40px;
        height: 36px;
    }
    .wer {
        display: contents;
    }
    .mitglied .name {
        font-size: var(--t-m);
        font-weight: 600;
        letter-spacing: -0.01em;
        line-height: 1.25;
        overflow-wrap: anywhere;
    }
    .alt {
        font-weight: 400;
        color: var(--leise);
    }
    .rolle {
        font-size: var(--t-s);
        color: var(--leise);
    }
    .rolle.falsch,
    .rolle.falsch .soll {
        color: #ffb4a8;
    }
    .soll {
        margin-left: 8px;
    }
    .soll::before {
        content: '≠ ';
    }
    .tag {
        font-size: 0.8125rem;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .th {
        text-align: right;
        color: var(--eis);
    }
    .kpfeld {
        text-align: right;
    }
    .kpmarke {
        color: #ffb4a8;
    }
    .mitglied.kp {
        box-shadow: inset 2px 0 0 #ffb4a8;
    }
    .aenderungen {
        grid-column: 2 / -1;
        display: flex;
        flex-wrap: wrap;
        gap: 4px 24px;
        font-size: var(--t-s);
    }
    .aend b {
        font-weight: 600;
        margin: 0 4px;
    }
    .regeln .regel {
        grid-template-columns: minmax(0, 1fr) auto;
        min-height: 48px;
    }
    .regel .name {
        font-size: var(--t-m);
        font-weight: 500;
    }

    @media (max-width: 900px) {
        .titelzeile,
        .clankopf .neben {
            grid-column: 1 / -1;
        }
        .kennzahlen,
        .eckdaten {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
        .clankopf {
            row-gap: 24px;
        }
        .mitglied {
            grid-template-columns: 36px minmax(0, 1fr) auto auto;
            gap: 12px;
        }
        .wer {
            display: flex;
            flex-direction: column;
            min-width: 0;
        }
        .mitglied .tag {
            display: none;
        }
        .aenderungen {
            grid-column: 1 / -1;
        }
    }
    @media (max-width: 640px) {
        .kennzahlen dd {
            font-size: 1.75rem;
        }
        .eckdaten {
            padding-top: 16px;
            gap: 8px 16px;
        }
        .eckdaten dd {
            font-size: var(--t-s);
        }
    }
</style>
