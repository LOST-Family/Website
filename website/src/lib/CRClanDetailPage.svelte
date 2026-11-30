<script lang="ts">
    import { onMount, createEventDispatcher } from 'svelte';
    import { fade } from 'svelte/transition';
    import { user, userOverride, hasRequiredRole } from './auth';
    import PlayerDetailModal from './PlayerDetailModal.svelte';
    import {
        badgeNameFromId,
        getArenaNum,
        getArenaImageUrl,
        hideOnError,
    } from './crUtils';
    import { getClanBadgeUrl } from './clanDisplay';
    import {
        ROLE_ORDER,
        getRoleDisplay,
        isRoleWrong,
        getPlayerName,
    } from './roleUtils';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;
    export let clanTag: string;
    export let backPath: string = '/cr/clans';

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
        badgeId: number;
        clanScore: number;
        clanWarTrophies: number;
        requiredTrophies: number;
        donationsPerWeek: number;
        members: number;
        clanChestStatus?: string;
        clanChestLevel?: number;
        // Upstream data
        maxKickpoints?: number;
        minSeasonWins?: number;
        kickpointsExpireAfterDays?: number;
        kickpointReasons?: Array<{ name: string; amount: number }>;
    }

    interface Player {
        tag: string;
        name: string;
        role: string;
        expLevel: number;
        arena?: { id: number; name: string };
        trophies: number;
        donations: number;
        donationsReceived: number;
        clanRank: number;
        previousClanRank: number;
        clanChestPoints?: number;
        // Upstream data (if available)
        userId?: string;
        isLinked?: boolean;
        discordId?: string;
        nickname?: string;
        avatar?: string;
        totalKickpoints?: number;
        activeKickpointsCount?: number;
        activeKickpointsSum?: number;
        activeKickpoints?: any[];
        // Mixed API Data
        username?: string;
        global_name?: string;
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
    let members: Player[] = [];
    let loading = true;
    let error: string | null = null;
    let searchQuery = '';
    let selectedPlayer: Player | null = null;
    let playerDetailsLoading = false;
    let enrichedTags = new Set<string>();
    let reiter: 'mitglieder' | 'status' | 'top' | 'regeln' | 'leitung' = 'mitglieder';

    function zurueck() {
        dispatch('navigate', backPath.startsWith('/') ? backPath.substring(1) : backPath);
    }

    // Die Clanfuehrung gilt in Clash Royale ueber alle Clans hinweg (Issue #24).
    // Sie kommt aus den Discord-Rollen und nicht aus der Mitgliederliste
    // dieses Clans — dort steht je nach Clan ein Zweit- oder Viertaccount.
    interface CrLeitung {
        userId: string;
        highestAccountTag: string;
        highestAccountName: string;
    }
    let crLeitung: CrLeitung[] = [];

    function normalizeTag(tag: string | undefined | null): string {
        return (tag || '').trim().replace(/^#/, '').toUpperCase();
    }

    $: viewerIsInClan = !!(
        $user &&
        members.some((m) =>
            ($user.linked_cr_players || []).some(
                (linkedTag) => normalizeTag(linkedTag) === normalizeTag(m.tag),
            ),
        )
    );
    $: viewerIsCoLeader = !!(
        $user &&
        members.some(
            (m) =>
                ($user.linked_cr_players || []).some(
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

    function isAtKickpointLimit(member: {
        activeKickpointsSum?: number;
    }): boolean {
        const maxKickpoints = toNumber(clan?.maxKickpoints);

        return (
            maxKickpoints > 0 && getActiveKickpointSum(member) >= maxKickpoints
        );
    }

    function crIsRoleWrong(current: any, expected: any): boolean {
        return isRoleWrong(current, expected, false);
    }

    async function enrichMembers(toEnrich: Player[]) {
        const missing = toEnrich.filter(
            (p) =>
                (!p.name || p.name.startsWith('#')) && !enrichedTags.has(p.tag),
        );

        if (missing.length === 0) return;

        missing.forEach((p) => enrichedTags.add(p.tag));

        const chunkSize = 5;
        for (let i = 0; i < missing.length; i += chunkSize) {
            const chunk = missing.slice(i, i + chunkSize);
            const results = await Promise.all(
                chunk.map(async (p) => {
                    try {
                        const encodedTag = encodeURIComponent(p.tag);
                        const res = await fetch(
                            `${apiBaseUrl}/api/cr/players/${encodedTag}`,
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
        try {
            const encodedTag = encodeURIComponent(clanTag);
            const clanRes = await fetch(
                `${apiBaseUrl}/api/cr/clans/${encodedTag}`,
                { credentials: 'include' },
            );
            if (!clanRes.ok) throw new Error('Clan nicht gefunden');
            clan = await clanRes.json();

            // Nur fuer Angemeldete, und ein Fehlschlag darf die Seite nicht
            // kosten: die Mitgliederliste ist das Wesentliche, die Fuehrung
            // die Ergaenzung.
            if ($user) {
                fetch(`${apiBaseUrl}/api/cr/coleaders`, {
                    credentials: 'include',
                })
                    .then((r) => (r.ok ? r.json() : []))
                    .then((d) => {
                        crLeitung = Array.isArray(d) ? d : [];
                        crLeitung.sort((a, b) =>
                            (a.highestAccountName || '').localeCompare(
                                b.highestAccountName || '',
                            ),
                        );
                    })
                    .catch(() => {
                        crLeitung = [];
                    });
            }

            const membersRes = await fetch(
                `${apiBaseUrl}/api/cr/clans/${encodedTag}/members`,
                { credentials: 'include' },
            );
            if (!membersRes.ok)
                throw new Error('Mitglieder konnten nicht geladen werden');
            const membersData = await membersRes.json();
            members = Array.isArray(membersData) ? membersData : [];

            // Sort members by role, then trophies
            members.sort((a, b) => {
                const rA = ROLE_ORDER[a.role] || 99;
                const rB = ROLE_ORDER[b.role] || 99;
                if (rA !== rB) return rA - rB;
                return (b.trophies || 0) - (a.trophies || 0);
            });

            enrichMembers(members);
        } catch (e) {
            error = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            loading = false;
        }
    }

    async function selectPlayer(player: Player) {
        selectedPlayer = player;
        playerDetailsLoading = true;

        try {
            const encodedTag = encodeURIComponent(player.tag);
            const [res, kpRes, idRes] = await Promise.all([
                fetch(`${apiBaseUrl}/api/cr/players/${encodedTag}`, {
                    credentials: 'include',
                }),
                fetch(
                    `${apiBaseUrl}/api/cr/players/${encodedTag}/kickpoints/details`,
                    { credentials: 'include' },
                ),
                fetch(`${apiBaseUrl}/api/cr/players/${encodedTag}/identity`, {
                    credentials: 'include',
                }),
            ]);

            const detailedPlayer = res.ok ? await res.json() : {};
            const kickpoints = kpRes.ok ? await kpRes.json() : [];
            const identity = idRes.ok ? await idRes.json() : {};

            selectedPlayer = {
                ...player,
                ...detailedPlayer,
                ...identity,
                activeKickpoints: kickpoints,
            };
        } catch (e) {
            console.error('Failed to fetch player details:', e);
        } finally {
            playerDetailsLoading = false;
        }
    }

    function closePlayerDetails() {
        selectedPlayer = null;
    }

    $: if (clanTag) {
        fetchClanData();
    }

    $: sortedByDonations = [...members]
        .sort((a, b) => (b.donations || 0) - (a.donations || 0))
        .slice(0, 3);
    $: sortedByTrophies = [...members]
        .sort((a, b) => (b.trophies || 0) - (a.trophies || 0))
        .slice(0, 3);

    $: filteredMembers = members
        .filter((m) => m.in_supercell && !m.is_new && !m.isHidden) // Hide new & hidden members, keep dirty ones in main list.
        .filter((m) => {
            const nameMatch =
                m.name?.toLowerCase().includes(searchQuery.toLowerCase()) ??
                false;
            const tagMatch =
                m.tag?.toLowerCase().includes(searchQuery.toLowerCase()) ??
                false;
            return nameMatch || tagMatch;
        });

    $: newMembers = members.filter((m) => m.is_new && !m.isHidden);
    $: leftMembers = members.filter((m) => m.is_left && !m.isHidden);
    $: changedMembers = members.filter((m) => m.is_dirty && !m.isHidden);
    $: hasDifferences =
        newMembers.length > 0 ||
        leftMembers.length > 0 ||
        changedMembers.length > 0;
</script>

<div class="clan-detail-page" in:fade={{ duration: 200 }}>
    {#if loading}
        <section class="seitenkopf">
            <h1 class="d">Clan wird <span class="eis">geladen</span></h1>
        </section>
        <div class="state"><div class="spinner"></div></div>
    {:else if error}
        <section class="seitenkopf">
            <h1 class="d">Clan nicht <span class="eis">verfügbar</span></h1>
            <p class="neben">{error}</p>
        </section>
        <div class="abschnitt knoepfe">
            <button class="knopf" on:click={fetchClanData}>Erneut versuchen</button>
            <button class="knopf zweit" on:click={zurueck}>Zurück</button>
        </div>
    {:else if clan}
        <section class="seitenkopf kopf-clan">
            <div class="titel">
                {#if getClanBadgeUrl(clan)}
                    <img class="wappen" src={getClanBadgeUrl(clan)} alt="" on:error={hideOnError} />
                {/if}
                <h1 class="d">{clan.name}<br /><span class="eis">Clan</span></h1>
            </div>
            <div class="neben">
                <button class="textlink zurueck" on:click={zurueck}>
                    ← {backPath === '/my-clans' ? 'Deine Clans' : backPath === '/admin/clans' ? 'Clan Admin' : 'Alle Clans'}
                </button>
                <span class="mono">{clan.tag}</span>
                {#if clan.description}
                    <p class="beschreibung">{clan.description}</p>
                {/if}
            </div>
        </section>

        <section class="kennzahlen">
            <div><b>{clan.clanScore?.toLocaleString('de-DE') ?? '0'}</b><span>Clan-Punkte</span></div>
            <div><b>{clan.members ?? '0'} / 50</b><span>Mitglieder</span></div>
            <div><b class="text">{clan.type === 'inviteOnly' ? 'Auf Einladung' : clan.type === 'open' ? 'Offen' : 'Geschlossen'}</b><span>Beitritt</span></div>
            <div><b>{(clan.requiredTrophies ?? 0).toLocaleString('de-DE')}</b><span>Benötigte Trophäen</span></div>
            <div><b>{(clan.donationsPerWeek ?? 0).toLocaleString('de-DE')}</b><span>Spenden pro Woche</span></div>
            <div><b>{(clan.clanWarTrophies ?? 0).toLocaleString('de-DE')}</b><span>Kriegstrophäen</span></div>
        </section>
        {#if clan.location?.name}
            <p class="standort unter">Standort: {clan.location.name}</p>
        {/if}

        <div class="reiter viele" role="tablist">
            <button role="tab" aria-selected={reiter === 'mitglieder'} class:aktiv={reiter === 'mitglieder'} on:click={() => (reiter = 'mitglieder')}>Mitglieder</button>
            {#if hasDifferences}
                <button role="tab" aria-selected={reiter === 'status'} class:aktiv={reiter === 'status'} on:click={() => (reiter = 'status')}>Abweichungen ({leftMembers.length + newMembers.length + changedMembers.length})</button>
            {/if}
            <button role="tab" aria-selected={reiter === 'top'} class:aktiv={reiter === 'top'} on:click={() => (reiter = 'top')}>Bestenliste</button>
            {#if clan.kickpointReasons && clan.kickpointReasons.length > 0}
                <button role="tab" aria-selected={reiter === 'regeln'} class:aktiv={reiter === 'regeln'} on:click={() => (reiter = 'regeln')}>Regelwerk</button>
            {/if}
            {#if crLeitung.length > 0}
                <button role="tab" aria-selected={reiter === 'leitung'} class:aktiv={reiter === 'leitung'} on:click={() => (reiter = 'leitung')}>Clanführung</button>
            {/if}
        </div>

        {#if reiter === 'status' && hasDifferences}
            <section class="bereich">
                <p class="unter erklaerung">Abweichungen zwischen Discord (Bot) und dem Spiel.</p>
                {#if leftMembers.length > 0}
                    <h2 class="titel-m">Mitglied bei uns, im Spiel nicht im Clan ({leftMembers.length})</h2>
                    <div class="liste">
                        {#each leftMembers as m (m.tag)}
                            <button class="zeile cr-zeile kurz" class:limit={isAtKickpointLimit(m)} on:click={() => selectPlayer(m)}>
                                <span class="wer">
                                    <span class="name">{getPlayerName(m)}</span>
                                    <span class="tag mono leise">{m.tag}{#if m.arena} <img class="arena" src={getArenaImageUrl(m.arena.id)} alt="" title="Arena {getArenaNum(m.arena.id)}" on:error={hideOnError} />{/if}</span>
                                </span>
                                <span class="rolle" class:falsch={crIsRoleWrong(m.role, m.upstream_role)}>
                                    {getRoleDisplay(m.role, 'cr')}
                                    {#if crIsRoleWrong(m.role, m.upstream_role)}
                                        <span class="abw">Beim Bot: {getRoleDisplay(m.upstream_role, 'cr')}</span>
                                    {/if}
                                </span>
                                {#if m.expLevel}{#if m.expLevel}<span class="mono leise lv">LV {m.expLevel}</span>{:else}<span></span>{/if}{/if}
                            </button>
                        {/each}
                    </div>
                {/if}
                {#if newMembers.length > 0}
                    <h2 class="titel-m">Im Spiel im Clan, bei uns kein Mitglied ({newMembers.length})</h2>
                    <div class="liste">
                        {#each newMembers as m (m.tag)}
                            <button class="zeile cr-zeile kurz" class:limit={isAtKickpointLimit(m)} on:click={() => selectPlayer(m)}>
                                <span class="wer">
                                    <span class="name">{getPlayerName(m)}</span>
                                    <span class="tag mono leise">{m.tag}{#if m.arena} <img class="arena" src={getArenaImageUrl(m.arena.id)} alt="" title="Arena {getArenaNum(m.arena.id)}" on:error={hideOnError} />{/if}</span>
                                </span>
                                <span class="rolle" class:falsch={crIsRoleWrong(m.role, m.upstream_role)}>
                                    {getRoleDisplay(m.role, 'cr')}
                                    {#if crIsRoleWrong(m.role, m.upstream_role)}
                                        <span class="abw">Beim Bot: {getRoleDisplay(m.upstream_role, 'cr')}</span>
                                    {/if}
                                </span>
                                {#if m.expLevel}<span class="mono leise lv">LV {m.expLevel}</span>{:else}<span></span>{/if}
                            </button>
                        {/each}
                    </div>
                {/if}
                {#if changedMembers.length > 0}
                    <h2 class="titel-m">Im Clan, aber Rolle oder Daten weichen ab ({changedMembers.length})</h2>
                    <div class="liste">
                        {#each changedMembers as m (m.tag)}
                            <button class="zeile cr-zeile kurz aendert" on:click={() => selectPlayer(m)}>
                                <span class="wer">
                                    <span class="name">{getPlayerName(m)}</span>
                                    <span class="tag mono leise">{m.tag}{#if m.arena} <img class="arena" src={getArenaImageUrl(m.arena.id)} alt="" title="Arena {getArenaNum(m.arena.id)}" on:error={hideOnError} />{/if}</span>
                                </span>
                                <span class="aenderungen">
                                    {#if m.name !== m.upstream_name && m.upstream_name}
                                        <span class="aend"><span class="leise">Name</span> {m.name} <span class="alt">statt {m.upstream_name}</span></span>
                                    {/if}
                                    {#if crIsRoleWrong(m.role, m.upstream_role)}
                                        <span class="aend"><span class="leise">Rolle</span> {getRoleDisplay(m.role, 'cr')} <span class="alt">beim Bot {getRoleDisplay(m.upstream_role, 'cr')}</span></span>
                                    {/if}
                                    {#if m.upstream_expLevel && String(m.expLevel) !== String(m.upstream_expLevel)}
                                        <span class="aend"><span class="leise">Level</span> {m.expLevel} <span class="alt">beim Bot {m.upstream_expLevel}</span></span>
                                    {/if}
                                </span>
                                {#if m.expLevel}<span class="mono leise lv">LV {m.expLevel}</span>{:else}<span></span>{/if}
                            </button>
                        {/each}
                    </div>
                {/if}
            </section>
        {:else if reiter === 'top'}
            <section class="bereich">
                <div class="top-spalten">
                    <div>
                        <h2 class="titel-m">Meiste Trophäen</h2>
                        <div class="liste">
                            {#each sortedByTrophies as player, i}
                                <button class="zeile kp-zeile" on:click={() => selectPlayer(player)}>
                                    <span><span class="mono leise platz">{i + 1}.</span> {player.name}</span>
                                    <span class="mono">{(player.trophies || 0).toLocaleString('de-DE')}</span>
                                </button>
                            {:else}
                                <p class="hinweis">Keine Mitglieder.</p>
                            {/each}
                        </div>
                    </div>
                    <div>
                        <h2 class="titel-m">Meiste Spenden</h2>
                        <div class="liste">
                            {#each sortedByDonations as player, i}
                                <button class="zeile kp-zeile" on:click={() => selectPlayer(player)}>
                                    <span><span class="mono leise platz">{i + 1}.</span> {player.name}</span>
                                    <span class="mono">{(player.donations || 0).toLocaleString('de-DE')}</span>
                                </button>
                            {:else}
                                <p class="hinweis">Keine Mitglieder.</p>
                            {/each}
                        </div>
                    </div>
                </div>
            </section>
        {:else if reiter === 'regeln' && clan.kickpointReasons && clan.kickpointReasons.length > 0}
            <section class="bereich">
                {#if clan.maxKickpoints || clan.kickpointsExpireAfterDays}
                    <div class="kennzahlen eng">
                        {#if clan.maxKickpoints}
                            <div><b>{clan.maxKickpoints}</b><span>Grenze</span></div>
                        {/if}
                        {#if clan.kickpointsExpireAfterDays}
                            <div><b>{clan.kickpointsExpireAfterDays} Tage</b><span>Verfall nach</span></div>
                        {/if}
                    </div>
                {/if}
                <div class="liste">
                    {#each [...clan.kickpointReasons].sort((a, b) => b.amount - a.amount) as reason}
                        <div class="zeile kp-zeile">
                            <span>{reason.name}</span>
                            <span class="mono">+{reason.amount}</span>
                        </div>
                    {/each}
                </div>
            </section>
        {:else if reiter === 'leitung' && crLeitung.length > 0}
            <section class="bereich">
                <p class="unter erklaerung">
                    Gilt für alle CR-Clans gemeinsam, aus den Discord-Rollen und nicht aus dieser Mitgliederliste. Genannt ist je Person ihr höchster Account.
                </p>
                <div class="liste">
                    {#each crLeitung as l (l.userId)}
                        <div class="zeile kp-zeile">
                            <span>{l.highestAccountName || 'Unbekannt'}</span>
                            <span class="mono leise">{l.highestAccountTag}</span>
                        </div>
                    {/each}
                </div>
            </section>
        {:else}
            <section class="bereich">
                <div class="werkzeug">
                    <h2 class="titel-m">{filteredMembers.length} von {clan.members ?? '0'} Mitgliedern</h2>
                    <input class="suche" type="search" aria-label="Mitglieder suchen" placeholder="Name oder Tag suchen" bind:value={searchQuery} />
                </div>

                <div class="liste mitglieder">
                    {#each filteredMembers as member (member.tag)}
                        <button
                            class="zeile cr-zeile"
                            class:limit={isAtKickpointLimit(member)}
                            class:kp={hasKickpointAccess}
                            on:click={() => selectPlayer(member)}
                        >
                            <span class="rang mono leise">{members.indexOf(member) + 1}</span>
                            <span class="wer">
                                <span class="name">
                                    {getPlayerName(member)}
                                    {#if member.userId}
                                        <span class="verknuepft-punkt" title="Mit Discord verknüpft" aria-label="Mit Discord verknüpft"></span>
                                    {/if}
                                    {#if member.is_diff && member.upstream_name && member.upstream_name !== member.name}
                                        <span class="alt" title="Name beim Bot">({member.upstream_name})</span>
                                    {/if}
                                </span>
                                <span class="tag mono leise">{member.tag}{#if member.arena} <img class="arena" src={getArenaImageUrl(member.arena.id)} alt="" title="Arena {getArenaNum(member.arena.id)}" on:error={hideOnError} />{/if}</span>
                            </span>
                            <span class="rolle" class:falsch={crIsRoleWrong(member.role, member.upstream_role)}>
                                {getRoleDisplay(member.role, 'cr')}
                                {#if crIsRoleWrong(member.role, member.upstream_role)}
                                    <span class="abw">Beim Bot: {getRoleDisplay(member.upstream_role, 'cr')}</span>
                                {/if}
                            </span>
                            {#if hasKickpointAccess}
                                <span class="mono leise kpzahl" class:rot={isAtKickpointLimit(member)} title="Aktive Kickpoints">
                                    {#if getActiveKickpointCount(member) > 0}{getActiveKickpointSum(member)}{#if clan?.maxKickpoints} / {clan.maxKickpoints}{/if} KP{/if}
                                </span>
                            {/if}
                            {#if member.expLevel}<span class="mono leise lv">LV {member.expLevel}</span>{:else}<span></span>{/if}
                            <span class="mono troph">{(member.trophies || 0).toLocaleString('de-DE')}</span>
                            <span class="mono leise spenden" title="Gespendet / erhalten">▲ {member.donations || 0} ▼ {member.donationsReceived || 0}</span>
                        </button>
                    {:else}
                        <p class="hinweis">Keine Mitglieder gefunden.</p>
                    {/each}
                </div>
            </section>
        {/if}
    {/if}

    <PlayerDetailModal
        isOpen={!!selectedPlayer && !playerDetailsLoading}
        player={selectedPlayer}
        gameType="cr"
        {theme}
        onClose={closePlayerDetails}
        {hasKickpointAccess}
        isAdmin={$user?.is_admin}
        onNavigateToProfile={(userId) =>
            dispatch('navigate', `profile/${userId}`)}
    />

    {#if selectedPlayer && playerDetailsLoading}
        <div class="modal-backdrop" transition:fade={{ duration: 200 }}>
            <div class="modal-loading-minimal">
                <div class="spinner"></div>
                <p>Spielerdetails laden …</p>
            </div>
        </div>
    {/if}
</div>

<style>
    .clan-detail-page {
        color: var(--text);
    }
    .state {
        display: flex;
        justify-content: center;
        padding: 64px var(--rand);
    }
    .spinner {
        width: 32px;
        height: 32px;
        border: 3px solid var(--linie);
        border-top-color: var(--akzent);
        border-radius: 50%;
        animation: spin 0.9s linear infinite;
    }
    @keyframes spin {
        to {
            transform: rotate(360deg);
        }
    }
    .abschnitt {
        display: flex;
        gap: 12px;
        flex-wrap: wrap;
    }
    .kopf-clan .titel {
        grid-column: 1 / 9;
        display: flex;
        align-items: center;
        gap: 24px;
    }
    .kopf-clan .titel h1 {
        grid-column: auto;
        overflow-wrap: anywhere;
    }
    .wappen {
        width: 72px;
        height: 72px;
        object-fit: contain;
        flex: none;
    }
    .kopf-clan .neben {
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
        grid-template-columns: repeat(3, 1fr);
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
    .suche:focus-visible {
        outline: none;
        border-color: var(--akzent);
    }
    .kp-zeile {
        grid-template-columns: minmax(0, 1fr) auto;
    }
    .platz {
        display: inline-block;
        min-width: 2.5ch;
    }
    .standort {
        margin: 0;
        padding: 12px var(--rand) 16px;
    }
    .zurueck {
        align-self: flex-start;
        color: var(--leise);
        padding: 0;
    }
    .erklaerung {
        margin: 0 0 24px;
        max-width: 64ch;
    }
    .bereich .titel-m {
        margin: 32px 0 12px;
    }
    .bereich .titel-m:first-child,
    .werkzeug .titel-m {
        margin-top: 0;
    }
    .top-spalten {
        display: grid;
        grid-template-columns: 1fr 1fr;
        gap: 48px;
    }
    .zeile.kp-zeile {
        width: 100%;
        text-align: left;
        color: inherit;
    }
    button.kp-zeile {
        cursor: pointer;
    }
    .cr-zeile {
        width: 100%;
        text-align: left;
        color: inherit;
        cursor: pointer;
        grid-template-columns: 28px minmax(0, 1fr) 180px 72px 56px 80px 128px;
        gap: 12px;
    }
    .cr-zeile:not(.kp) {
        grid-template-columns: 28px minmax(0, 1fr) 180px 56px 80px 128px;
    }
    .cr-zeile.kurz {
        grid-template-columns: minmax(0, 1fr) 220px 56px;
    }
    .cr-zeile.aendert {
        grid-template-columns: minmax(0, 1fr) minmax(0, 2fr) 56px;
    }
    .arena {
        width: 20px;
        height: 20px;
        object-fit: contain;
        vertical-align: middle;
        margin-left: 6px;
    }
    .wer {
        min-width: 0;
    }
    .cr-zeile .name {
        font-size: var(--t-l);
        font-weight: 600;
        letter-spacing: -0.02em;
        line-height: 1.1;
        overflow-wrap: anywhere;
    }
    .cr-zeile .tag {
        display: block;
        margin-top: 2px;
    }
    .alt {
        color: var(--leise);
        font-weight: 400;
        font-size: var(--t-s);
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
    .rolle .abw {
        display: block;
        color: var(--eis);
    }
    .troph,
    .kpzahl,
    .spenden,
    .lv {
        text-align: right;
        font-size: 0.8125rem;
    }
    .troph {
        font-size: var(--t-m);
    }
    .kpzahl.rot {
        color: #ffb4a8;
    }
    .cr-zeile.limit {
        box-shadow: inset 2px 0 0 #ff8a7a;
    }
    .aenderungen {
        display: flex;
        flex-direction: column;
        gap: 4px;
        font-size: var(--t-s);
    }
    .aend .leise {
        display: inline-block;
        min-width: 5ch;
    }
    .aend .alt {
        margin-left: 8px;
        color: var(--eis);
    }
    .modal-backdrop {
        position: fixed;
        inset: 0;
        background: rgba(0, 0, 0, 0.7);
        display: flex;
        align-items: center;
        justify-content: center;
        z-index: 1000;
    }
    .modal-loading-minimal {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 16px;
        color: var(--text);
    }


    @media (max-width: 760px) {
        .kopf-clan .titel {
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
        .top-spalten {
            grid-template-columns: 1fr;
            gap: 32px;
        }
        .suche {
            width: 100%;
        }
        .cr-zeile,
        .cr-zeile:not(.kp),
        .cr-zeile.kurz,
        .cr-zeile.aendert {
            grid-template-columns: minmax(0, 1fr) auto;
            gap: 4px 12px;
            padding-block: 12px;
        }
        .cr-zeile .rang {
            display: none;
        }
        .cr-zeile .wer {
            grid-column: 1;
            grid-row: 1;
        }
        .cr-zeile .troph {
            grid-column: 2;
            grid-row: 1;
        }
        .cr-zeile .lv {
            display: none;
        }
        .cr-zeile .rolle,
        .cr-zeile .aenderungen {
            grid-column: 1;
            grid-row: 2;
        }
        .cr-zeile .kpzahl {
            grid-column: 2;
            grid-row: 2;
        }
        .cr-zeile .spenden {
            grid-column: 1 / 3;
            grid-row: 3;
            text-align: left;
        }
        .cr-zeile.kurz .lv {
            display: block;
            grid-column: 2;
            grid-row: 1;
        }
    }
</style>
