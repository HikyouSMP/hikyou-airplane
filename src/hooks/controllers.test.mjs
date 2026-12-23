// Run with: node --conditions=browser --test src/hooks/controllers.test.mjs
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import test from 'node:test';
import { parseAst, transformWithOxc } from 'vite';
import { compileModule } from 'svelte/compiler';
import { flushSync } from 'svelte';
import { effect_root, push, pop, mutable_source, get, set } from 'svelte/internal/client';

const require = createRequire(import.meta.url);
const environment = { invoke: async () => {}, language: 'ja', listeners: new Map(), currentWindow: {} };
globalThis.__hikyouControllerTest = environment;
const cache = new Map();
const mockCore = 'export const invoke = (...args) => globalThis.__hikyouControllerTest.invoke(...args);';
const mockTranslation = 'export function createTranslation() { return { get language() { return globalThis.__hikyouControllerTest.language; } }; }';
const mockI18n = 'export default { get language() { return globalThis.__hikyouControllerTest.language; }, t: key => key };';
const mockWindow = 'export function getCurrentWindow() { return globalThis.__hikyouControllerTest.currentWindow; }';
const mockEvents = `export async function listen(name, callback) {
    if (globalThis.__hikyouControllerTest.listen) return globalThis.__hikyouControllerTest.listen(name, callback);
    const listeners = globalThis.__hikyouControllerTest.listeners;
    const callbacks = listeners.get(name) ?? new Set();
    callbacks.add(callback); listeners.set(name, callbacks);
    return () => callbacks.delete(callback);
}`;
const dataUrl = source => `data:text/javascript;base64,${Buffer.from(source).toString('base64')}`;

async function moduleUrl(filename) {
    filename = path.resolve(filename);
    if (cache.has(filename)) return cache.get(filename);
    const pending = (async () => {
        if (filename.endsWith('.json')) {
            return dataUrl(`export default ${JSON.stringify(JSON.parse(readFileSync(filename, 'utf8')))};`);
        }
        // TypeScript 7 has no JavaScript compiler API; use the parser Vite ships.
        let source = (await transformWithOxc(readFileSync(filename, 'utf8'), filename)).code;
        if (filename.endsWith('.svelte.ts')) source = compileModule(source, { filename, generate: 'client' }).js.code;
        const edits = [];
        for (const statement of parseAst(source).body) {
            if (statement.type !== 'ImportDeclaration') continue;
            const specifier = statement.source.value;
            let url;
            if (specifier === '@tauri-apps/api/core') url = dataUrl(mockCore);
            else if (specifier === '@tauri-apps/api/event') url = dataUrl(mockEvents);
            else if (specifier === '@tauri-apps/api/window') url = dataUrl(mockWindow);
            else if (specifier.endsWith('/i18n.svelte')) url = dataUrl(mockTranslation);
            else if (specifier.endsWith('/i18n')) url = dataUrl(mockI18n);
            else if (specifier.startsWith('.')) {
                const base = path.resolve(path.dirname(filename), specifier);
                const resolved = [base, base + '.ts', base + '.js'].find(existsSync);
                assert.ok(resolved, `Cannot resolve ${specifier} from ${filename}`);
                url = await moduleUrl(resolved);
            } else url = pathToFileURL(require.resolve(specifier)).href;
            edits.push([statement.source.start, statement.source.end, JSON.stringify(url)]);
        }
        for (const [start, end, replacement] of edits.reverse()) source = source.slice(0, start) + replacement + source.slice(end);
        return dataUrl(source);
    })();
    cache.set(filename, pending);
    return pending;
}

const load = async name => import(await moduleUrl(`src/${name}.svelte.ts`));

const modRow = (patch = {}) => ({ key: 'modrinth:sodium', projectId: 'sodium', objectId: null,
    name: 'Sodium', iconUrl: null, desired: 'excluded', source: 'recommended', active: null,
    reason: 'excluded', canEnable: true, canExclude: true, canInherit: true, ...patch });
const modSnapshot = (profileId = 'first', revision = 'r1', rows = [modRow()]) => ({
    profileId, revision, activeRevisionId: 'active', target: { mcVersion: '1.21', loader: 'fabric', loaderVersion: null }, rows,
    requested: { intent: { schema: 1, profileId, requirements: [], excludedProjects: ['sodium'] },
        activeRevisionId: 'active', pending: false, preparation: null },
});
const modDecision = (patch = {}) => ({ id: 'proposal', profileId: 'first',
    target: '1.22', phase: 'pending',
    omitted: [{ key: 'modrinth:sodium', name: 'Sodium' }], baselineTarget: 'baseline', expectedRevision: 'r1', ...patch });

test('Mod lifecycle choices retain absent exclusions and enforce backend capabilities', async () => {
    const { toggleChoice, choiceAllowed, visibleDecisions, decisionActions } = await import(await moduleUrl('src/features/mods/model/modLifecycle.ts'));
    const absent = modRow();
    assert.equal(absent.active, null);
    assert.equal(toggleChoice(absent), 'include');
    assert.equal(toggleChoice(modRow({ reason: 'legacyExcluded', desired: 'notRequested' })), 'include');
    assert.equal(toggleChoice(modRow({ reason: 'defaultOff', desired: 'notRequested' })), 'include');
    assert.equal(toggleChoice(modRow({ desired: 'required', reason: 'pending' })), 'exclude');
    assert.equal(toggleChoice(modRow({ desired: 'notRequested', reason: 'dependency', active: { enabled: true }, canExclude: false })), null);
    for (const choice of ['include', 'exclude', 'inherit']) {
        assert.equal(choiceAllowed(absent, choice), true);
        assert.equal(choiceAllowed(modRow({ canEnable: false, canExclude: false, canInherit: false }), choice), false);
    }
    const decisions = ['pending', 'deferred', 'accepted', 'revoked'].map(phase => modDecision({ id: phase, phase }));
    assert.deepEqual(visibleDecisions(decisions, false).map(item => item.phase), ['pending']);
    assert.deepEqual(visibleDecisions(decisions, true).map(item => item.phase), ['pending', 'deferred', 'accepted']);
    assert.deepEqual(decisionActions('pending'), ['defer', 'accept']);
    assert.deepEqual(decisionActions('deferred'), ['accept']);
    assert.deepEqual(decisionActions('accepted'), ['revoke']);
    assert.deepEqual(decisionActions('revoked'), []);
});

test('Mod failure details retain bounded causes and operations without exposing arbitrary backend text', async () => {
    const { modLifecycleFailure } = await import(await moduleUrl('src/features/mods/model/modLifecycleFailure.ts'));
    const operation = 'set_profile_mod_choice';
    for (const [message, code] of [
        ['Mod choices changed; refresh before applying this action', 'stale'],
        ['Mod decision inputs changed; refresh before answering', 'stale'],
        ['profile_mismatch', 'profile_mismatch'],
        ['Mod decision not found', 'missing'],
        ['Exact local Mod object is unavailable; import it again', 'local_object_missing'],
        ['Cannot read Mod decision: C:\\private\\state.json; token=secret', 'state_unreadable'],
        ['Invalid Mod decision; changes are blocked: private value', 'state_invalid'],
        ['Profile is running: private profile', 'busy'],
        ['Permission denied: /private/path', 'permission_denied'],
        ['Mod provider unavailable: https://private.invalid/?token=secret', 'provider_unavailable'],
        ['mod_resolution_limit: search states; private log', 'resolution_limit'],
        ['mod_resolution_unsatisfiable: private log', 'resolution_unsatisfiable'],
    ]) {
        const failure = modLifecycleFailure(new Error(message), operation);
        assert.deepEqual(failure, { operation, code, kind: 'error' });
        assert.doesNotMatch(JSON.stringify(failure), /private|secret|state\.json|https:/);
    }
    for (const reason of ['C:\\private\\name token=secret', '<script>private</script>', { message: 'private', code: 'secret' }, 'x'.repeat(100000)]) {
        const failure = modLifecycleFailure(reason, 'get_mod_decisions');
        assert.equal(failure.code, 'unknown');
        assert.ok(JSON.stringify(failure).length < 128);
        assert.doesNotMatch(JSON.stringify(failure), /private|secret|script/);
    }
});

test('deferred decisions do not send revoke because waiting is not active permission', async () => {
    const { useModDecisions } = await load('features/mods/state/useModDecisions');
    const calls = [];
    environment.invoke = async (command, args) => { calls.push([command, args]); return [modDecision({ phase: 'deferred' })]; };
    const { value, destroy } = mount(useModDecisions);
    await settle();
    await value.answer(value.decisions[0], 'revoke');
    assert.deepEqual(calls.map(([command]) => command), ['get_mod_decisions']);
    destroy();
});

test('known decisions can be answered during a background read without replaying its stale response', async () => {
    const { useModDecisions } = await load('features/mods/state/useModDecisions');
    const background = deferred();
    const calls = [];
    let reads = 0;
    let current = modDecision();
    environment.invoke = async (command, args) => {
        calls.push([command, args]);
        if (command === 'get_mod_decisions') {
            if (++reads === 2) return background.promise;
            return [{ ...current }];
        }
        current = modDecision({ phase: 'deferred', expectedRevision: 'r2' });
    };
    const { value, destroy } = mount(useModDecisions);
    await settle();
    const known = value.decisions[0];
    const refreshing = value.refresh();
    assert.equal(value.loading, true);
    await value.answer(known, 'defer');
    assert.deepEqual(calls.find(([command]) => command === 'answer_mod_decision'), ['answer_mod_decision', {
        profileId: 'first', proposalId: 'proposal', expectedRevision: 'r1', action: 'defer',
    }]);
    assert.equal(value.decisions[0].phase, 'deferred');
    background.resolve([known]);
    await refreshing;
    assert.equal(value.decisions[0].phase, 'deferred');
    assert.equal(value.decisions[0].expectedRevision, 'r2');
    assert.equal(calls.filter(([command]) => command === 'answer_mod_decision').length, 1);
    destroy();
});

test('Mod snapshot uses one authoritative read and choice keys, with no optimistic change or duplicate mutation', async () => {
    const { useModSnapshot } = await load('features/mods/state/useModSnapshot');
    const pending = deferred();
    const calls = [];
    environment.invoke = async (command, args) => {
        calls.push([command, args]);
        if (command === 'get_profile_mod_snapshot') return modSnapshot();
        if (command === 'set_profile_mod_choice') return pending.promise;
        assert.fail(`Unexpected legacy command: ${command}`);
    };
    const { value, destroy } = mount(() => useModSnapshot(() => 'first'));
    await settle();
    assert.deepEqual(calls.map(([command]) => command), ['get_profile_mod_snapshot']);
    assert.equal(value.snapshot.rows[0].key, 'modrinth:sodium');
    const change = value.choose('modrinth:sodium', 'include');
    await value.choose('modrinth:sodium', 'include');
    assert.equal(value.busy, true);
    value.retry();
    await settle();
    assert.equal(value.busy, true, 'retry cannot unlock an in-flight write');
    assert.equal(value.snapshot.rows[0].desired, 'excluded');
    assert.deepEqual(calls[1], ['set_profile_mod_choice', { key: 'modrinth:sodium', choice: 'include', profileId: 'first', expectedRevision: 'r1' }]);
    pending.resolve(modSnapshot('first', 'r2', [modRow({ desired: 'required', reason: 'pending' })]));
    await change;
    assert.equal(calls.length, 2);
    assert.equal(value.snapshot.revision, 'r2');
    assert.equal(value.snapshot.rows[0].desired, 'required');
    assert.equal(value.busy, false);
    destroy();
    await settle();
    for (const name of ['mods://prepared', 'mods://requests-changed', 'mods://decisions-changed']) assert.equal(environment.listeners.get(name)?.size, 0);
});

test('stale Mod choices reload without replay and use the new revision only on a fresh user action', async () => {
    const { useModSnapshot } = await load('features/mods/state/useModSnapshot');
    const calls = [];
    let reads = 0;
    environment.invoke = async (command, args) => {
        calls.push([command, args]);
        if (command === 'get_profile_mod_snapshot') return modSnapshot('first', ++reads === 1 ? 'r1' : 'r2');
        throw new Error('stale revision with private local path');
    };
    const { value, destroy } = mount(() => useModSnapshot(() => 'first'));
    await settle();
    await value.choose('modrinth:sodium', 'include');
    assert.equal(value.changeFailed, true);
    assert.equal(value.failures[0].operation, 'set_profile_mod_choice');
    assert.doesNotMatch(JSON.stringify(value.failures), /private local path/);
    assert.equal(value.snapshot.revision, 'r2');
    assert.deepEqual(calls.map(([command]) => command), ['get_profile_mod_snapshot', 'set_profile_mod_choice', 'get_profile_mod_snapshot']);
    await value.choose('modrinth:sodium', 'inherit');
    assert.equal(calls[3][1].expectedRevision, 'r2');
    assert.equal(calls[3][1].choice, 'inherit');
    destroy();
});

test('a delayed choice response cannot replace a newer event snapshot', async () => {
    const { useModSnapshot } = await load('features/mods/state/useModSnapshot');
    const pending = deferred();
    const calls = [];
    let revision = 'r1';
    environment.invoke = async (command, args) => {
        calls.push([command, args]);
        if (command === 'get_profile_mod_snapshot') return modSnapshot('first', revision);
        return pending.promise;
    };
    const { value, destroy } = mount(() => useModSnapshot(() => 'first'));
    await settle();
    const change = value.choose('modrinth:sodium', 'include');
    revision = 'r3';
    for (const listener of environment.listeners.get('mods://prepared')) listener({ payload: { profileId: 'first' } });
    await settle();
    assert.equal(value.snapshot.revision, 'r3');
    pending.resolve(modSnapshot('first', 'r2'));
    await change;
    assert.equal(value.snapshot.revision, 'r3');
    assert.equal(calls.filter(([command]) => command === 'set_profile_mod_choice').length, 1);
    destroy();
});

test('unknown Mod snapshot blocks writes, exposes retry and rejects mismatched profile data', async () => {
    const { useModSnapshot } = await load('features/mods/state/useModSnapshot');
    const calls = [];
    let outcome = 'error';
    environment.invoke = async (command, args) => {
        calls.push([command, args]);
        if (command !== 'get_profile_mod_snapshot') assert.fail('Unknown state cannot mutate');
        if (outcome === 'error') throw new Error('unreadable private state');
        return modSnapshot(outcome === 'mismatch' ? 'other' : 'first');
    };
    const { value, destroy } = mount(() => useModSnapshot(() => 'first'));
    await settle();
    assert.equal(value.loadFailed, true);
    await value.choose('modrinth:sodium', 'include');
    await value.install({ projectId: 'other' });
    assert.equal(calls.length, 1);
    outcome = 'mismatch';
    await value.refresh();
    assert.equal(value.loadFailed, true);
    assert.equal(value.snapshot, null);
    outcome = 'good';
    value.retry();
    await settle();
    assert.equal(value.loadFailed, false);
    assert.equal(value.snapshot.profileId, 'first');
    destroy();
});

test('Mod snapshot refreshes all lifecycle events, ignores other profiles and late profile results', async () => {
    const { useModSnapshot } = await load('features/mods/state/useModSnapshot');
    const late = deferred();
    const selected = mutable_source('first');
    let reads = 0;
    environment.invoke = async (_command, args) => {
        reads++;
        return reads === 1 ? late.promise : modSnapshot(args.profileId, `r${reads}`);
    };
    const { value, destroy } = mount(() => useModSnapshot(() => get(selected)));
    await settle();
    set(selected, 'second');
    await settle();
    late.resolve(modSnapshot('first'));
    await settle();
    assert.equal(value.snapshot.profileId, 'second');
    for (const name of ['mods://prepared', 'mods://requests-changed', 'mods://decisions-changed']) {
        const before = reads;
        for (const listener of environment.listeners.get(name)) listener({ payload: { profileId: 'first' } });
        await settle();
        assert.equal(reads, before);
        for (const listener of environment.listeners.get(name)) listener({ payload: { profileId: 'second' } });
        await settle();
        assert.equal(reads, before + 1);
    }
    destroy();
});

test('Mod controllers reject actions between a profile switch and effect cleanup', async () => {
    const { useModSnapshot } = await load('features/mods/state/useModSnapshot');
    const { useModDecisions } = await load('features/mods/state/useModDecisions');
    const calls = [];
    const selected = mutable_source('first');
    environment.invoke = async (command, args) => {
        calls.push([command, args]);
        if (command === 'get_profile_mod_snapshot') return modSnapshot(args.profileId);
        if (command === 'get_mod_decisions') return [modDecision({ profileId: args.profileId })];
        assert.fail('stale-profile UI cannot mutate');
    };
    const snapshot = mount(() => useModSnapshot(() => get(selected)));
    const decisions = mount(() => useModDecisions(() => get(selected)));
    await settle();
    const proposal = decisions.value.decisions[0];
    set(selected, 'second');
    const include = snapshot.value.choose('modrinth:sodium', 'include');
    const answer = decisions.value.answer(proposal, 'accept');
    await Promise.all([include, answer]);
    await settle();
    assert.equal(calls.every(([command]) => command.startsWith('get_')), true);
    assert.equal(snapshot.value.snapshot.profileId, 'second');
    assert.equal(decisions.value.decisions[0].profileId, 'second');
    snapshot.destroy(); decisions.destroy();
});

test('Mod decisions answer using backend revisions and retain durable defer, accept and revoke state', async () => {
    const { useModDecisions } = await load('features/mods/state/useModDecisions');
    let persisted = modDecision();
    const calls = [];
    let reply = deferred();
    environment.invoke = async (command, args) => {
        calls.push([command, args]);
        if (command === 'get_mod_decisions') return [{ ...persisted }];
        await reply.promise;
        persisted = { ...persisted, phase: { defer: 'deferred', accept: 'accepted', revoke: 'revoked' }[args.action], expectedRevision: persisted.expectedRevision + 'x' };
    };
    let mounted = mount(() => useModDecisions(() => 'first'));
    await settle();
    for (const [action, phase] of [['defer', 'deferred'], ['accept', 'accepted'], ['revoke', 'revoked']]) {
        const before = mounted.value.decisions[0];
        reply = deferred();
        const answer = mounted.value.answer(before, action);
        assert.equal(mounted.value.decisions[0].phase, before.phase);
        await mounted.value.answer(before, action);
        const last = calls.at(-1);
        assert.deepEqual(last, ['answer_mod_decision', { profileId: 'first', proposalId: 'proposal', expectedRevision: before.expectedRevision, action }]);
        reply.resolve();
        await answer;
        assert.equal(mounted.value.decisions[0].phase, phase);
        mounted.destroy();
        mounted = mount(() => useModDecisions(() => 'first'));
        await settle();
        assert.equal(mounted.value.decisions[0].phase, phase, 'phase survives remount');
    }
    assert.equal(calls.filter(([command]) => command === 'answer_mod_decision').length, 3);
    mounted.destroy();
});

test('decision failures remain visible, reload without replay, and block answers after a failed read', async () => {
    const { useModDecisions } = await load('features/mods/state/useModDecisions');
    let reads = 0;
    let failRead = false;
    const calls = [];
    environment.invoke = async (command, args) => {
        calls.push([command, args]);
        if (command === 'get_mod_decisions') {
            reads++;
            if (failRead) throw new Error('private raw state');
            return [modDecision({ expectedRevision: `r${reads}` })];
        }
        throw new Error('stale decision');
    };
    const { value, destroy } = mount(useModDecisions);
    await settle();
    const old = value.decisions[0];
    await value.answer(old, 'accept');
    assert.equal(value.answerFailed, true);
    assert.equal(value.decisions[0].expectedRevision, 'r2');
    assert.deepEqual(calls.map(([command]) => command), ['get_mod_decisions', 'answer_mod_decision', 'get_mod_decisions']);
    await value.answer(old, 'accept');
    assert.equal(calls.length, 3, 'old proposal is not replayed');
    failRead = true;
    await value.refresh();
    assert.equal(value.loadFailed, true);
    await value.answer(value.decisions[0], 'accept');
    assert.equal(calls.length, 4);
    failRead = false;
    value.retry();
    await settle();
    assert.equal(value.loadFailed, false);
    destroy();
});

test('main Mod decisions refresh on all lifecycle events and clean up event listeners', async () => {
    const { useModDecisions } = await load('features/mods/state/useModDecisions');
    const calls = [];
    environment.invoke = async (command, args) => { calls.push([command, args]); return []; };
    const { destroy } = mount(useModDecisions);
    await settle();
    assert.deepEqual(calls[0], ['get_mod_decisions', { profileId: null }]);
    for (const name of ['mods://prepared', 'mods://requests-changed', 'mods://decisions-changed']) {
        const before = calls.length;
        for (const listener of environment.listeners.get(name)) listener({ payload: { profileId: 'any-profile' } });
        await settle();
        assert.equal(calls.length, before + 1);
    }
    destroy();
    for (const name of ['mods://prepared', 'mods://requests-changed', 'mods://decisions-changed']) assert.equal(environment.listeners.get(name)?.size, 0);
});

test('Mod lifecycle event subscription failures are visible and retry reconnects both controllers', async context => {
    context.after(() => { delete environment.listen; });
    const { useModSnapshot } = await load('features/mods/state/useModSnapshot');
    const { useModDecisions } = await load('features/mods/state/useModDecisions');
    environment.invoke = async command => command === 'get_profile_mod_snapshot' ? modSnapshot() : [];
    for (const create of [() => useModSnapshot(() => 'first'), useModDecisions]) {
        environment.listen = async () => { throw new Error('event connection failed'); };
        const { value, destroy } = mount(create);
        await settle();
        assert.equal(value.eventsFailed, true);
        assert.equal(value.loadFailed, false, 'usable read is not mistaken for a working subscription');
        delete environment.listen;
        value.retry();
        await settle();
        assert.equal(value.eventsFailed, false);
        for (const name of ['mods://prepared', 'mods://requests-changed', 'mods://decisions-changed']) assert.equal(environment.listeners.get(name)?.size, 1);
        destroy();
    }
});

test('Mod lifecycle subscriptions resolving after disposal are stopped and cannot trigger a read', async context => {
    context.after(() => { delete environment.listen; });
    const { useModSnapshot } = await load('features/mods/state/useModSnapshot');
    const { useModDecisions } = await load('features/mods/state/useModDecisions');
    let reads = 0;
    environment.invoke = async () => { reads++; assert.fail('disposed controllers cannot fetch'); };
    for (const create of [() => useModSnapshot(() => 'first'), useModDecisions]) {
        const pending = [];
        let stopped = 0;
        environment.listen = async () => {
            const subscription = deferred();
            pending.push(subscription);
            return subscription.promise;
        };
        const { destroy } = mount(create);
        destroy();
        for (const subscription of pending) subscription.resolve(() => stopped++);
        await settle();
        assert.equal(stopped, 3);
    }
    assert.equal(reads, 0);
});

test('Mod lifecycle UI names omissions and warns before a single explicit decision without opening worlds or taking focus', () => {
    const read = file => readFileSync(`src/${file}`, 'utf8');
    const decisions = read('features/mods/ModDecisions.svelte');
    assert.match(decisions, /composition_warning/);
    assert.doesNotMatch(decisions, /mod_decisions\.confirm_/);
    assert.ok(decisions.indexOf('composition_warning') < decisions.indexOf('await model.answer'));
    assert.match(decisions, /if\(applied && action==="accept"\)await onAccepted/);
    assert.match(decisions, /#each decision\.omitted as mod/);
    assert.match(decisions, /<li>\{mod\.name\}<\/li>/);
    assert.doesNotMatch(decisions, /\.focus\(|autofocus|<dialog|aria-modal|open_world|upload/i);
    assert.doesNotMatch(decisions, /disabled=\{[^}]*model\.loading/, 'background reads cannot disable known decision buttons');
    const panel = read('features/mods/ModsPanel.svelte');
    assert.doesNotMatch(panel, /get_profile_mods|get_profile_mod_requests|toggle_profile_mod|remove_profile_mod|remove_requested_mod/);
    assert.match(panel, /onEntryInherit/);
    const en = JSON.parse(read('locales/en.json'));
    const ja = JSON.parse(read('locales/ja.json'));
    for (const section of ['mod_lifecycle', 'mod_decisions', 'mod_failures']) assert.deepEqual(Object.keys(en[section]).sort(), Object.keys(ja[section]).sort());
    assert.match(en.mod_decisions.composition_warning, /worlds.*configuration.*Back up/);
    assert.equal(typeof en.mod_requests.decision_required, 'string');
    assert.equal(typeof ja.mod_requests.decision_required, 'string');
    for (const locale of [en, ja]) {
        for (const action of ['defer', 'accept', 'revoke', 'composition_warning']) assert.equal(typeof locale.mod_decisions[action],'string');
        assert.match(locale.mod_decisions.omission_count,/\{\{count\}\}/);
    }
});

test('Mod removal shortcuts preserve text, caret, IME, controls, scope and held-key boundaries', async () => {
    const { isModRemovalKey, removalStep } = await import(await moduleUrl('src/features/mods/modRemovalKeys.ts'));
    const scope = { blocked: false, query: '', queryInput: true, otherControl: false, selectionStart: 0, selectionEnd: 0 };
    const key = { key: 'Delete', altKey: false, ctrlKey: false, metaKey: false, shiftKey: false, repeat: false, isComposing: false };
    for (const name of ['Delete', 'Backspace']) {
        const event = { ...key, key: name };
        assert.equal(isModRemovalKey(event, scope), true);
        for (const patch of [{ query: 'abc' }, { query: ' ' }, { selectionStart: 1, selectionEnd: 1 }, { selectionStart: 0, selectionEnd: 2 }, { selectionStart: null, selectionEnd: null }, { otherControl: true }, { blocked: true }]) {
            assert.equal(isModRemovalKey(event, { ...scope, ...patch }), false);
        }
        for (const flag of ['repeat', 'isComposing', 'ctrlKey', 'metaKey', 'shiftKey', 'altKey']) {
            assert.equal(isModRemovalKey({ ...event, [flag]: true }, scope), false);
        }
    }
    assert.equal(isModRemovalKey({ ...key, key: 'ArrowLeft', altKey: true }, { ...scope, query: 'installed search' }), true);
    assert.equal(isModRemovalKey({ ...key, key: 'ArrowLeft', altKey: true, repeat: true }, scope), false);
    const armed = removalStep(null, 'first');
    assert.deepEqual(armed, { pending: 'first', remove: false });
    assert.deepEqual(removalStep(armed.pending, 'first'), { pending: null, remove: true });
    assert.deepEqual(removalStep(armed.pending, 'second'), { pending: 'second', remove: false });
    assert.deepEqual(removalStep(null, 'first'), armed, 'cancelled confirmation must arm again');
});

test('Mod icons never use raw remote src and recover across failure and URL changes', async () => {
    const { useModIcon } = await load('features/mods/state/useModIcon');
    const old = deferred();
    const current = deferred();
    const calls = [];
    const good = 'data:image/png;base64,AAAA';
    const { value, destroy } = mount(() => useModIcon(async (url, project) => { calls.push([url, project]); return calls.length === 1 ? old.promise : current.promise; }));
    const first = value.load('https://cdn.modrinth.com/data/old.png', 'first');
    assert.equal(value.src, null);
    assert.equal(value.status, 'loading');
    const second = value.load(null, 'second');
    current.resolve({ data_url: good, warning: 'icon_cache_write_failed' });
    await second;
    assert.equal(value.src, good);
    assert.equal(value.cacheWarning, true);
    old.reject('private path or network failure');
    await first;
    assert.equal(value.src, good, 'old rejection must not hide current icon');
    const request = value.request;
    await value.load(null, 'second');
    value.imageFailed(good, request);
    assert.equal(value.src, good, 'old image error must not hide identical newer data');
    value.imageFailed(good, value.request);
    assert.equal(value.src, null);
    assert.equal(value.status, 'decode_failed');
    await value.load(null, 'second');
    assert.equal(value.src, good, 'new load resets image failure');
    assert.deepEqual(calls[1], [null, 'second'], 'missing saved URL uses explicit project metadata only');
    destroy();
});

test('Mod icon failures are bounded diagnostics and late/disposed results are ignored', async () => {
    const { useModIcon } = await load('features/mods/state/useModIcon');
    const { value, destroy } = mount(() => useModIcon(async () => { throw new Error('/private/path token'); }));
    await value.load(null, 'known-project');
    assert.equal(value.status, 'unavailable');
    await value.load(null, null);
    assert.equal(value.status, 'missing');
    const pending = deferred();
    const late = mount(() => useModIcon(async () => pending.promise));
    const loading = late.value.load(null, 'known-project');
    late.value.dispose();
    pending.resolve({ data_url: 'https://evil.invalid/icon', warning: null });
    await loading;
    assert.equal(late.value.src, null);
    late.destroy();
    const invalid = mount(() => useModIcon(async () => ({ data_url: 'https://evil.invalid/icon', warning: null })));
    await invalid.value.load(null, 'project');
    assert.equal(invalid.value.status, 'unsupported');
    invalid.destroy();
    destroy();
});

const reportFixture = () => ({
    context: { code: 'mod_resolution_limit', limit: 'search_states_projects', counters: { states: 20001, projects: 128, roots: 12 } },
    title: 'Launch error: mod_resolution_limit',
    body: 'Resolution limit: search states/projects\nNo partial solution accepted.',
});

test('launch reporting prepares locally and cannot open or copy before explicit review', async () => {
    const { useLaunchReport } = await load('features/launch/state/useLaunchReport');
    const calls = [];
    const copies = [];
    const { value, destroy } = mount(() => useLaunchReport({
        invoke: async (command, args) => { calls.push([command, args]); return reportFixture(); },
        copy: async text => { copies.push(text); },
    }));
    assert.deepEqual(calls, []);
    await value.open();
    await value.copy();
    await value.prepare('mod_resolution_limit: search states/projects; token=private');
    assert.equal(calls.length, 1);
    assert.equal(calls[0][0], 'prepare_launch_error_report');
    await value.open();
    await value.copy();
    assert.equal(calls.length, 1);
    assert.deepEqual(copies, []);
    value.reviewed = true;
    await value.open();
    assert.deepEqual(calls[1], ['open_launch_error_report', { context: reportFixture().context, reviewed: true }]);
    assert.equal(JSON.stringify(calls[1]).includes('private'), false);
    await value.copy();
    assert.deepEqual(copies, [`${reportFixture().title}\n\n${reportFixture().body}`]);
    await value.prepare('new error');
    assert.equal(value.reviewed, false);
    assert.equal(value.result, null);
    destroy();
});

test('launch report failures stay visible, support fallback, and never expose raw exception text', async () => {
    const { useLaunchReport } = await load('features/launch/state/useLaunchReport');
    let failPrepare = true;
    let failCopy = true;
    const { value, destroy } = mount(() => useLaunchReport({
        invoke: async command => {
            if (command === 'prepare_launch_error_report' && !failPrepare) return reportFixture();
            throw new Error('private token and path');
        },
        copy: async () => { if (failCopy) throw new Error('private clipboard error'); },
    }));
    await value.prepare('failure');
    assert.equal(value.failure, 'prepare_failed');
    assert.equal(value.preview, null);
    failPrepare = false;
    await value.prepare('failure');
    value.reviewed = true;
    await value.open();
    assert.equal(value.failure, 'open_failed');
    assert.notEqual(value.preview, null);
    await value.copy();
    assert.equal(value.failure, 'copy_failed');
    assert.equal(value.result, null);
    failCopy = false;
    await value.copy();
    assert.equal(value.failure, null);
    assert.equal(value.result, 'copied');
    destroy();
});

test('launch report ignores stale preparations and does not repeat pending external actions', async () => {
    const { useLaunchReport } = await load('features/launch/state/useLaunchReport');
    const pending = deferred();
    let preparations = 0;
    let opens = 0;
    const { value, destroy } = mount(() => useLaunchReport({
        invoke: async command => {
            if (command === 'prepare_launch_error_report') return ++preparations === 1 ? pending.promise : reportFixture();
            opens++;
            return pending.promise;
        },
        copy: async () => {},
    }));
    const stale = value.prepare('old');
    await value.prepare('new');
    value.reviewed = true;
    const open = value.open();
    await value.open();
    assert.equal(opens, 1);
    value.dispose();
    pending.resolve({ ...reportFixture(), title: 'stale' });
    await stale;
    await open;
    assert.equal(value.preview.title, reportFixture().title);
    assert.equal(value.result, null);
    destroy();
});
const reactive = initial => {
    const source = mutable_source(initial);
    return { get current() { return get(source); }, set current(next) { set(source, next); } };
};
const apply = (previous, update) => typeof update === 'function' ? update(previous) : update;
const deferred = () => {
    let resolve;
    let reject;
    const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
    return { promise, resolve, reject };
};
const settle = async () => { for (let i = 0; i < 5; i++) await Promise.resolve(); flushSync(); };
function keyboard(context) {
    const previous = new Map();
    class Element extends EventTarget { closest() { return null; } }
    class Input extends Element { focus() {} select() {} }
    for (const [name, value] of Object.entries({ window: new EventTarget(), HTMLElement: Element, HTMLInputElement: Input, HTMLTextAreaElement: Input })) {
        previous.set(name, Object.getOwnPropertyDescriptor(globalThis, name));
        Object.defineProperty(globalThis, name, { configurable: true, value });
    }
    context.after(() => {
        for (const [name, descriptor] of previous) {
            if (descriptor) Object.defineProperty(globalThis, name, descriptor);
            else delete globalThis[name];
        }
    });
    return (key, extra = {}) => {
        const event = new Event('keydown', { cancelable: true });
        Object.assign(event, { key, code: key, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, repeat: false }, extra);
        window.dispatchEvent(event);
        return event;
    };
}
function mount(create) {
    let value;
    const destroy = effect_root(() => {
        push({}, true);
        value = create();
        pop();
    });
    flushSync();
    return { value, destroy };
}

test('manual version refresh wins over late automatic reads and coalesces duplicate clicks', async context => {
    const { useVersionManifest } = await load('app/useVersionManifest');
    const automatic = deferred(), manual = deferred();
    const previous = environment.invoke;
    const list = release => ({ latest: { release, snapshot: 'snapshot' }, versions: [] });
    let requests = 0;
    environment.invoke = async (name, args) => {
        if (name === 'get_version_manifest') return list('old');
        if (args.automatic) return automatic.promise;
        requests++;
        return manual.promise;
    };
    const { value, destroy } = mount(useVersionManifest);
    context.after(() => { destroy(); environment.invoke = previous; });
    await settle();
    assert.equal(value.manifest.latest.release, 'old');
    const update = value.refresh();
    assert.equal(value.refresh(), update);
    assert.equal(requests, 1);
    manual.resolve(list('new'));
    assert.equal(await update, true);
    automatic.resolve(list('stale'));
    await settle();
    assert.equal(value.manifest.latest.release, 'new');
    assert.equal(value.loading, false);
    environment.invoke = async () => { throw new Error('offline'); };
    await assert.rejects(value.refresh(), /offline/);
    assert.equal(value.manifest.latest.release, 'new');
    assert.equal(value.loading, false);
});

test('Java monitors share a read and a late result cannot undo a manual check', async context => {
    const { useJavaInventory } = await import(await moduleUrl('src/features/java/useJavaInventory.svelte.ts'));
    const pending = deferred();
    const previous = environment.invoke;
    let calls = 0;
    environment.invoke = (command, args) => {
        assert.equal(command, 'get_java_debug_info');
        assert.equal(args.memoryMb, 4096);
        calls++;
        return pending.promise;
    };
    context.after(() => { environment.invoke = previous; });
    const settings = mount(() => useJavaInventory(() => 4096));
    context.after(settings.destroy);
    const debug = mount(() => useJavaInventory(() => 4096));
    context.after(debug.destroy);
    assert.equal(calls, 1);
    const updated = { installations: [{ major: 25 }], checks: [] };
    settings.value.publish(updated);
    pending.resolve({ installations: [], checks: [] });
    await settle();
    assert.deepEqual(settings.value.inventory, updated);
    assert.deepEqual(debug.value.inventory, updated);
});

async function entryFixture(context) {
    const { useWorldEntry } = await load('features/multiplayer/useWorldEntry');
    const world = { id: 'world', hostedHere: true, mcVersion: '1.21' };
    const group = { id: 'group', worlds: [world] };
    const calls = [];
    const previous = environment.invoke;
    environment.invoke = async (command, args) => {
        calls.push(command);
        switch (command) {
            case 'open_hosted_entry': return { address: 'localhost', mcVersion: world.mcVersion };
            case 'get_mod_template': return { revision: 'revision' };
            case 'list_profiles': return [];
            case 'stop_hosted_server': return;
            case 'set_group_world_profile':
                world.clientProfileId = args.profileId;
                return group;
            default: throw new Error(command);
        }
    };
    const options = {
        account: 'player', runStates: {}, t: key => key, select() {},
        directory: {
            groups: [group], servers: { world: { state: 'running' } },
            updateGroup() {}, async refresh() {}, async reconcile() {},
        },
        create: async () => ({ id: 'client' }),
        launch: async () => { calls.push('launch'); },
    };
    const { value, destroy } = mount(() => useWorldEntry(options));
    context.after(() => { destroy(); environment.invoke = previous; });
    return { options, calls, world, entry: value, join: () => value.join(group, world) };
}

test('stopped profile preparation cannot bind, launch or clear a later attempt', async context => {
    const { options, calls, world, entry, join } = await entryFixture(context);
    const first = deferred(), second = deferred();
    let count = 0;
    options.create = () => (++count === 1 ? first : second).promise;
    const stale = join();
    await settle();
    assert.equal(count, 1);
    await entry.stop(world);
    const current = join();
    await settle();
    first.resolve({ id: 'stale' });
    await stale;
    assert.equal(entry.playStatus(world), 'groups.join_making_client');
    assert.ok(!calls.includes('set_group_world_profile'));
    second.resolve({ id: 'current' });
    await current;
    assert.equal(world.clientProfileId, 'current');
    assert.equal(calls.filter(call => call === 'launch').length, 1);
    assert.equal(entry.playStatus(world), '');
});

test('a deferred join retry cannot launch as a different account', async context => {
    const { options, calls, join } = await entryFixture(context);
    let retry;
    options.launch = async (_, address, resume) => { retry = resume; };
    await join();
    options.account = 'other';
    await retry();
    assert.equal(calls.filter(call => call === 'open_hosted_entry').length, 1);
});

test('a closed server directory ignores events even before registration resolves', async context => {
    const { useServerDirectory } = await import(await moduleUrl('src/features/multiplayer/useServerDirectory.svelte.ts'));
    const previous = { invoke: environment.invoke, listen: environment.listen };
    const doc = Object.getOwnPropertyDescriptor(globalThis, 'document');
    globalThis.document = new EventTarget();
    const registering = deferred();
    const callbacks = new Map();
    const removed = [];
    environment.invoke = async () => [];
    environment.listen = async (name, callback) => {
        callbacks.set(name, callback);
        await registering.promise;
        return () => removed.push(name);
    };
    context.after(() => {
        Object.assign(environment, previous);
        if (doc) Object.defineProperty(globalThis, 'document', doc);
        else delete globalThis.document;
    });
    const { value, destroy } = mount(useServerDirectory);
    await settle();
    destroy();
    callbacks.get('hosted-server://presence')({ payload: { id: 'a', players: ['late'] } });
    registering.resolve();
    await settle();
    assert.equal(value.players.a, undefined);
    assert.deepEqual(removed.sort(), ['hosted-server://presence', 'hosted-server://state']);
});

test('server snapshots preserve newer events independently for each server and roster', async context => {
    const { useServerDirectory } = await import(await moduleUrl('src/features/multiplayer/useServerDirectory.svelte.ts'));
    const previous = environment.invoke;
    const doc = Object.getOwnPropertyDescriptor(globalThis, 'document');
    globalThis.document = new EventTarget();
    const row = (id, state, players = []) => ({ status: 'ok', manifest: { id }, state, players });
    let listed = [row('a', 'running'), row('b', 'starting')];
    environment.invoke = async command => command === 'list_groups' ? [] : listed;
    const { value, destroy } = mount(useServerDirectory);
    context.after(() => {
        destroy();
        environment.invoke = previous;
        if (doc) Object.defineProperty(globalThis, 'document', doc);
        else delete globalThis.document;
    });
    await settle();
    const pending = deferred();
    listed = pending.promise;
    const poll = value.reconcile();
    for (const callback of environment.listeners.get('hosted-server://state')) {
        callback({ payload: { id: 'a', state: 'stopping' } });
    }
    for (const callback of environment.listeners.get('hosted-server://presence')) {
        callback({ payload: { id: 'b', players: ['new'] } });
    }
    pending.resolve([row('a', 'running'), row('b', 'running', ['old'])]);
    await poll;
    assert.equal(value.servers.a.state, 'stopping');
    assert.equal(value.servers.b.state, 'running');
    assert.deepEqual(value.players.b, ['new']);
});

function launchFixture() {
    const calls = [];
    const profile = { id: 'first', name: 'First', mcVersion: '1.21', loader: 'vanilla' };
    const state = {
        savedAuth: { username: 'Player', uuid: 'uuid' }, profiles: [profile], activeProfileId: profile.id,
        settings: { game: { memoryMb: 2048 }, advanced: { keepLauncherVisible: true } },
        profileRunStates: {}, gameError: undefined,
        launchingProfileIdRef: { current: null }, launchStartedAtRef: { current: new Map() },
        handleWebviewLogin: async () => { calls.push(['login']); },
    };
    for (const key of ['profiles', 'activeProfileId', 'profileRunStates', 'gameError']) {
        state['set' + key[0].toUpperCase() + key.slice(1)] = update => { state[key] = apply(state[key], update); };
    }
    environment.invoke = async (command, args) => { calls.push([command, args]); };
    return { state, profile, calls };
}

test('state controllers expose current values and support updater setters', async () => {
    const { useLaunchState } = await load('features/launch/state/useLaunchState');
    const { value, destroy } = mount(useLaunchState);
    value.setProfileRunStates({ first: { phase: 'running', dlProgress: null } });
    value.setProfileRunStates(previous => ({ ...previous, second: { phase: 'launching', dlProgress: null } }));
    assert.equal(value.profileRunStates.first.phase, 'running');
    assert.equal(value.profileRunStates.second.phase, 'launching');
    value.setGameError('failure');
    assert.equal(value.gameError, 'failure');
    destroy();
});

test('launch actions read current parameters instead of creation-time snapshots', async context => {
    const { useProfileActions } = await load('features/profiles/state/useProfileActions');
    const { state, calls } = launchFixture();
    const { value: actions, destroy } = mount(() => useProfileActions(state));
    context.after(destroy);
    state.profiles = [{ id: 'second', name: 'Second', mcVersion: '1.22', loader: 'vanilla' }];
    state.activeProfileId = 'second';
    state.settings = { ...state.settings, game: { memoryMb: 6144 } };
    state.settings.game.javaOverrides = { '21': '/custom/java-21/bin/java' };
    await actions.handleLaunchGame(state.profiles[0]);
    const launch = calls.find(([command]) => command === 'launch_game')[1].request;
    assert.equal(launch.profileId, 'second');
    assert.equal(launch.memoryMb, 6144);
    assert.equal(launch.version, '1.22');
    assert.deepEqual(launch.javaOverrides, { '21': '/custom/java-21/bin/java' });
});

test('required setup opens the selected profile instead of swallowing the launch failure', async () => {
    const { useProfileActions } = await load('features/profiles/state/useProfileActions');
    const { state, profile } = launchFixture();
    const opened = [];
    state.onSetupRequired = id => opened.push(id);
    environment.invoke = async command => {
        if (command === 'launch_game') throw new Error('plus_play_setup_required');
    };
    const { value, destroy } = mount(() => useProfileActions(state));
    await value.handleLaunchGame(profile);
    assert.deepEqual(opened, [profile.id]);
    assert.deepEqual(state.profileRunStates, {});
    destroy();
});

test('closing during loader lookup cannot publish or prompt for a new profile', async () => {
    const { useProfileCreation } = await load('features/profiles/state/useProfileCreation');
    const versions = deferred();
    const calls = [];
    environment.invoke = async command => { calls.push(command); return versions.promise; };
    const { value, destroy } = mount(() => useProfileCreation(assert.fail, assert.fail));
    const pending = value.create('1.21', 'fabric');
    destroy();
    versions.resolve([{ stable: true, version: '1' }]);
    assert.equal(await pending, null);
    assert.deepEqual(calls, ['get_fabric_versions']);
});

test('smart launch delegates resolution to backend and cancellation prevents late UI success', async context => {
    const { useProfileActions } = await load('features/profiles/state/useProfileActions');
    const { state, calls } = launchFixture();
    state.profiles[0].id = 'smart:latest-plus';
    state.activeProfileId = 'smart:latest-plus';
    const loader = deferred();
    environment.invoke = async (command, args) => { calls.push([command, args]); if (command === 'launch_game') return loader.promise; };
    const { value: actions, destroy } = mount(() => useProfileActions(state));
    context.after(destroy);
    const launch = actions.handleLaunchGame(state.profiles[0]);
    await actions.handleStopGame(state.activeProfileId);
    loader.resolve({ mcVersion: '1.21', loader: 'fabric', loaderVersion: '0.17', revisionId: 'prepared' });
    await launch;
    assert.equal(calls.some(([command]) => command === 'get_fabric_versions'), false);
    assert.equal(calls.filter(([command]) => command === 'launch_game').length, 1);
    assert.deepEqual(state.profileRunStates, {});
    assert.equal(state.gameError, undefined);
    assert.equal(state.launchStartedAtRef.current.size, 0);
});

test('Quick Play routes blocked launches to the affected profile without approving omissions', async context => {
    const {useProfileActions}=await load('features/profiles/state/useProfileActions');
    const {state,profile,calls}=launchFixture();
    environment.invoke=async (command,args)=>{
        calls.push([command,args]);
        if(command==='launch_game')throw new Error('mod_decision_required: review');
    };
    const {value:actions,destroy}=mount(()=>useProfileActions(state));
    context.after(destroy);
    let resumes=0;
    await actions.handleLaunchGame(profile,{quickPlay:'127.0.0.1:25565',retryJoin:async()=>{resumes++}});
    assert.equal(actions.reviewProfile.id,profile.id);
    assert.equal(calls.some(([command])=>command==='answer_mod_decision'),false);
    assert.deepEqual(state.profileRunStates,{});
    assert.equal(resumes,0);
    await actions.resumeReview();
    await actions.resumeReview();
    assert.equal(resumes,1);
    assert.equal(actions.reviewProfile,null);
});

test('stopping an in-flight launch stops again after spawn and never resurrects running state', async context => {
    const { useProfileActions } = await load('features/profiles/state/useProfileActions');
    const { state, calls, profile } = launchFixture();
    const spawned = deferred();
    environment.invoke = async (command, args) => { calls.push([command, args]); if (command === 'launch_game') return spawned.promise; };
    const { value: actions, destroy } = mount(() => useProfileActions(state));
    context.after(destroy);
    const launch = actions.handleLaunchGame(profile);
    await actions.handleLaunchGame(profile);
    assert.equal(calls.filter(([command]) => command === 'launch_game').length, 1);
    await actions.handleStopGame(profile.id);
    spawned.resolve();
    await launch;
    assert.equal(calls.filter(([command]) => command === 'stop_game').length, 2);
    assert.deepEqual(state.profileRunStates, {});
    assert.equal(state.gameError, undefined);
});

test('launch completion cannot overwrite a newer backend-prepared target', async context => {
    const { useProfileActions } = await load('features/profiles/state/useProfileActions');
    const { state } = launchFixture();
    const pending = deferred();
    state.profiles[0] = { ...state.profiles[0], id: 'smart:latest-plus', kind: 'smart', resolved: { mcVersion: '1.21', loader: 'fabric', loaderVersion: '0.16' } };
    state.activeProfileId = 'smart:latest-plus';
    environment.invoke = async command => command === 'launch_game' ? pending.promise : undefined;
    const { value: actions, destroy } = mount(() => useProfileActions(state));
    context.after(destroy);
    const action = actions.handleLaunchGame(state.profiles[0]);
    state.profiles = state.profiles.map(profile => ({ ...profile, resolved: { mcVersion: '1.22', loader: 'fabric', loaderVersion: '0.17' } }));
    pending.resolve({ mcVersion: '1.21', loader: 'fabric', loaderVersion: '0.16' });
    await action;
    assert.equal(state.profiles[0].resolved.mcVersion, '1.22');
});

test('an early game exit is not overwritten by a late launch response', async context => {
    const { useProfileActions } = await load('features/profiles/state/useProfileActions');
    const { state, profile } = launchFixture();
    const spawned = deferred();
    environment.invoke = async command => command === 'launch_game' ? spawned.promise : undefined;
    const { value: actions, destroy } = mount(() => useProfileActions(state));
    context.after(destroy);
    const launch = actions.handleLaunchGame(profile);
    state.profileRunStates = {};
    spawned.resolve();
    await launch;
    assert.deepEqual(state.profileRunStates, {});
});

test('profile creation lock rejects duplicate submissions and releases after completion', async context => {
    const { useProfileActions } = await load('features/profiles/state/useProfileActions');
    const { state } = launchFixture();
    const created = deferred();
    environment.invoke = async command => command === "preview_profile_mod_template" ? {revision:"r1",token:"token",items:[]} : created.promise;
    const { value: actions, destroy } = mount(() => useProfileActions(state));
    context.after(destroy);
    const first = actions.handleCreateProfile('1.21', 'vanilla', 'New');
    assert.equal(await actions.handleCreateProfile('1.21', 'vanilla', 'New'), null);
    created.resolve({ id: 'new', name: 'New', mcVersion: '1.21', loader: 'vanilla' });
    assert.equal((await first).id, 'new');
    assert.equal((await actions.handleCreateProfile('1.21', 'vanilla', 'New')).id, 'new');
});

test('profile creation reviews unavailable defaults before committing and serializes different targets', async context => {
    const {useProfileActions}=await load('features/profiles/state/useProfileActions');
    const {state}=launchFixture();const calls=[];
    environment.invoke=async(command,args)=>{
        calls.push([command,args]);
        if(command==='get_fabric_versions')return [{version:'fixture',stable:true}];
        if(command==='preview_profile_mod_template')return {revision:'template-v1',token:'target-v1',items:[{projectId:'ready',status:'available'},{projectId:'later',status:'unavailable'}]};
        if(command==='create_profile')return {id:'new',name:'New',mcVersion:args.mcVersion,loader:args.loader};
        throw new Error('unexpected command');
    };
    const {value,destroy}=mount(()=>useProfileActions(state));context.after(destroy);
    const creation=value.handleCreateProfile('1.21','fabric');await settle();
    assert.equal(value.creationReview.preview.revision,'template-v1');
    assert.equal(calls.some(([command])=>command==='create_profile'),false);
    assert.equal(await value.handleCreateProfile('1.22','fabric'),null);
    value.answerCreation(['ready']);assert.equal((await creation).id,'new');
    assert.deepEqual(calls.find(([command])=>command==='create_profile')[1].templatePreview,{revision:'template-v1',token:'target-v1',projectIds:['ready']});
    const cancelled=value.handleCreateProfile('1.22','fabric');await settle();value.answerCreation(null);assert.equal(await cancelled,null);
    assert.equal(calls.filter(([command])=>command==='create_profile').length,1);
});

test('template saves do not publish optimistic state and reject writes after unreadable state', async () => {
    const {useModTemplate}=await load('features/mods/state/useModTemplate');
    const initial={revision:'r1',entries:[],folders:[],legacyEntries:[],migrationRequired:false};
    let fail=false;const calls=[];
    environment.invoke=async(command,args)=>{calls.push([command,args]);if(command==='get_mod_template'){if(fail)throw new Error('unreadable');return structuredClone(initial);}throw new Error('Permission denied');};
    const {value,destroy}=mount(useModTemplate);await settle();
    await value.save([{projectId:'new',name:'New',iconUrl:null,loaders:null,folderId:null}],[]);
    assert.deepEqual(value.snapshot,initial);assert.equal(value.failure.code,'permission_denied');
    fail=true;await value.save([],[]);assert.equal(value.snapshot,null);const before=calls.length;
    await value.save([],[]);assert.equal(calls.length,before,'unknown template state cannot authorize a write');
    destroy();
});

test('legacy snapshot preferences migrate to one explicit version channel', async () => {
    const { mergeSettings } = await load('features/management/state/useSettings');
    assert.equal(mergeSettings({}).game.versionChannel, 'release');
    const migrated = mergeSettings({ game: { showSnapshots: true } });
    assert.equal(migrated.game.versionChannel, 'snapshot');
    assert.equal(Object.hasOwn(migrated.game, 'showSnapshots'), false);
    assert.equal(mergeSettings({ game: { showSnapshots: true, versionChannel: 'release' } }).game.versionChannel, 'release');
    assert.equal(mergeSettings({ game: { versionChannel: 'invalid' } }).game.versionChannel, 'release');
});

test('game log retains chronological tail and classifies milestones once per run', async () => {
    const { GameLog } = await import(await moduleUrl('src/features/launch/state/gameLog.ts'));
    const log = new GameLog();
    assert.equal(log.append('Loading Minecraft'), 'loader_start');
    assert.equal(log.append('Loading Minecraft'), null);
    for (let i = 0; i < 2010; i++) log.append(String(i));
    assert.deepEqual(log.recent(), Array.from({length: 2000}, (_, i) => String(i + 10)));
});

test('abnormal exit parses the final log once and ignores a previous run after restart', async () => {
    const { useGameEvents } = await load('features/launch/state/useGameEvents');
    environment.listeners = new Map();
    environment.currentWindow = { show: async () => {}, setFocus: async () => {} };
    const { state } = launchFixture();
    const reads = [];
    const late = deferred();
    environment.invoke = async (command, args) => {
        if (command === 'get_latest_crash_analysis') return null;
        assert.equal(command, 'parse_crash_log');
        reads.push(args.logLines);
        return reads.length === 1 ? { diagnosis: { summary: 'Parsed' } } : late.promise;
    };
    const { destroy } = mount(() => useGameEvents({ ...state, setDebugInfo: () => {} }));
    await settle();
    assert.equal(environment.listeners.get('game://log').size, 1);
    const emit = (name, data) => [...environment.listeners.get('game://' + name)][0]({
        payload: { profile_id: 'first', ...data }
    });
    state.launchStartedAtRef.current.set('first', 1);
    emit('launching');
    emit('log', { line: 'crash' });
    await emit('exit', { exit_code: 1 });
    assert.deepEqual(reads, [['crash']]);
    assert.equal(state.gameError, 'Parsed');
    state.launchStartedAtRef.current.set('first', 2);
    emit('launching');
    emit('log', { line: 'another run' });
    const exiting = emit('exit', { exit_code: 1 });
    await settle();
    state.launchStartedAtRef.current.set('first', 3);
    late.resolve({ diagnosis: { summary: 'Stale' } });
    await exiting;
    assert.deepEqual(reads[1], ['another run']);
    assert.equal(state.gameError, 'Parsed');
    assert.equal(state.launchStartedAtRef.current.get('first'), 3);
    destroy();
});

test('deletion retains its original target when confirmation changes during the request', async () => {
    const { useProfileDeletion } = await load('features/profiles/state/useProfileDeletion');
    const pending = deferred();
    let profiles = [{ id: 'first' }, { id: 'second' }];
    environment.invoke = async () => pending.promise;
    const { value, destroy } = mount(() => useProfileDeletion({
        get profiles() { return profiles; }, setProfiles: update => { profiles = apply(profiles, update); },
        activeProfileId: null, setActiveProfileId: () => {}, isProfileBusy: () => false, profileRunStates: {},
    }));
    value.handleDeleteProfile('first');
    const deletion = value.handleDeleteProfileConfirm();
    value.handleDeleteProfile('second');
    pending.resolve();
    await deletion;
    assert.deepEqual(profiles.map(profile => profile.id), ['second']);
    assert.equal(value.deleteConfirmId, 'second');
    destroy();
});

test('settings getters and reference stay synchronized and pending save is cancelled on destroy', async context => {
    context.mock.timers.enable({ apis: ['setTimeout'] });
    const { useSettings } = await load('features/management/state/useSettings');
    const calls = [];
    environment.invoke = async command => { calls.push(command); };
    const { value, destroy } = mount(useSettings);
    value.applyLoadedSettings(value.settings);
    value.updateSettings(previous => ({ ...previous, game: { ...previous.game, memoryMb: 4096 } }));
    assert.equal(value.settings.game.memoryMb, 4096);
    assert.equal(value.settingsRef.current.game.memoryMb, 4096);
    destroy();
    context.mock.timers.tick(500);
    assert.deepEqual(calls, []);
});

test('retirement blocks duplicate submissions, keeps failures visible and supports undo', async () => {
    const { useProfileDeletion } = await load('features/profiles/state/useProfileDeletion');
    let profiles = [{ id: 'first', name: 'First' }];
    const first = deferred();
    const calls = [];
    environment.invoke = async command => { calls.push(command); return first.promise; };
    const { value, destroy } = mount(() => useProfileDeletion({
        get profiles() { return profiles; }, setProfiles: update => { profiles = apply(profiles, update); },
        activeProfileId: null, setActiveProfileId: () => {}, isProfileBusy: () => false, profileRunStates: {},
    }));
    value.handleDeleteProfile('first');
    const pending = value.handleDeleteProfileConfirm();
    await value.handleDeleteProfileConfirm();
    assert.equal(calls.length, 1);
    first.reject('in use');
    await pending;
    assert.equal(value.error, 'in use');
    assert.equal(profiles.length, 1);
    environment.invoke = async command => { calls.push(command); return command === 'restore_retired_profile' ? { id: 'first', name: 'First' } : undefined; };
    await value.handleDeleteProfileConfirm();
    assert.equal(value.retired, true);
    assert.equal(profiles.length, 0);
    assert.equal(value.error, null);
    await value.handleRestore();
    assert.equal(value.deleteConfirmId, null);
    assert.equal(profiles[0].id, 'first');
    destroy();
});

test('settings saves remain ordered and failure stays visible until a successful retry', async context => {
    context.mock.timers.enable({ apis: ['setTimeout'] });
    const { useSettings } = await load('features/management/state/useSettings');
    const first = deferred();
    const calls = [];
    environment.invoke = async (_command, args) => {
        calls.push(args.settings.game.memoryMb);
        if (calls.length === 1) return first.promise;
        if (calls.length === 2) throw new Error('disk full');
    };
    const { value, destroy } = mount(useSettings);
    value.updateSettings(previous => ({ ...previous, game: { ...previous.game, memoryMb: 1024 } }));
    context.mock.timers.tick(500);
    await settle();
    assert.deepEqual(calls, []); // No writes before a successful read.
    value.applyLoadedSettings(value.settings);
    value.updateSettings(previous => ({ ...previous, game: { ...previous.game, memoryMb: 4096 } }));
    context.mock.timers.tick(500);
    await settle();
    value.updateSettings(previous => ({ ...previous, game: { ...previous.game, memoryMb: 6144 } }));
    context.mock.timers.tick(500);
    await settle();
    assert.deepEqual(calls, [4096]);
    first.resolve();
    await settle();
    assert.deepEqual(calls, [4096, 6144]);
    assert.match(value.error, /disk full/);
    await value.retrySave();
    assert.deepEqual(calls, [4096, 6144, 6144]);
    assert.equal(value.error, null);
    value.markSettingsLoaded('corrupt settings');
    await value.retrySave();
    assert.equal(calls.length, 3);
    assert.equal(value.error, 'corrupt settings');
    destroy();
});

test('profile navigation restores the parent, drops missing routes and keeps home under tools', async () => {
    const { useAppNavigation } = await load('app/navigation/useAppNavigation');
    const ids = mutable_source(['one', 'two']);
    const { value, destroy } = mount(() => useAppNavigation(id => get(ids).includes(id)));
    try {
        value.openLibrary('missing');
        assert.equal(value.view, 'home');
        value.openLibrary('one');
        value.openMods('two');
        assert.equal(value.profileId, 'two');
        value.back();
        assert.equal(value.view, 'library');
        assert.equal(value.profileId, 'one');
        set(ids, ['two']);
        flushSync();
        assert.equal(value.view, 'home');
        value.settings();
        assert.equal(value.showsHome, true);
        value.back();
        assert.equal(value.profileId, null);
    } finally { destroy(); }
});

test('Escape closes only the foremost surface and releases its listener', async context => {
    const key = keyboard(context);
    const { useEscapeHandling } = await load('app/navigation/useEscapeHandling');
    const closed = [];
    const args = {
        activeView: 'mods', loginOpen: true, showAccounts: true,
        closeLogin() { closed.push('login'); args.loginOpen = false; },
        setShowAccounts() { closed.push('accounts'); args.showAccounts = false; },
        onBack() { closed.push('back'); },
    };
    const { destroy } = mount(() => useEscapeHandling(args));
    key('Escape');
    key('Escape');
    key('Escape');
    destroy();
    key('Escape');
    assert.deepEqual(closed, ['login', 'accounts', 'back']);
});

test('a late diagnostics probe cannot overwrite a launch or publish after close', async () => {
    const { useDiagnostics } = await load('features/management/state/useDiagnostics');
    const visible = mutable_source(true);
    const probe = deferred();
    const paths = deferred();
    environment.invoke = async command => {
        if (command === 'get_java_debug_info') return probe.promise;
        if (command === 'get_launcher_paths') return paths.promise;
        if (command === 'get_secure_storage_diagnostics') return { backend: 'fixture' };
        return [];
    };
    let info = null;
    const { destroy } = mount(() => useDiagnostics(() => get(visible),
        () => ({ game: { memoryMb: 4096 } }), update => { info = apply(info, update); }));
    await settle();
    info = { ...info, lastProfileId: 'a', javaPath: 'live', freetypeLibraries: ['library'] };
    probe.resolve({ found: true, java_path: 'default' });
    await settle();
    assert.equal(info.javaPath, 'live');
    assert.deepEqual(info.freetypeLibraries, ['library']);
    assert.equal(info.storageBackend, 'fixture');
    flushSync(() => set(visible, false));
    paths.resolve({ root: 'late' });
    await settle();
    assert.deepEqual(info.launcherPaths, {});
    destroy();
});

test('stopped game exits skip crash analysis and event listeners are disposed', async () => {
    const { useGameEvents } = await load('features/launch/state/useGameEvents');
    environment.listeners = new Map();
    const calls = [];
    environment.invoke = async command => { calls.push(command); };
    const { state } = launchFixture();
    // launchFixture configures invoke too; use this test's command recorder.
    environment.invoke = async command => { calls.push(command); };
    state.profileRunStates = { first: { phase: 'running', dlProgress: null } };
    state.launchStartedAtRef.current.set('first', 1);
    const { destroy } = mount(() => useGameEvents({ ...state, setDebugInfo: () => {} }));
    await settle();
    const exits = environment.listeners.get('game://exit');
    assert.equal(exits.size, 1);
    await [...exits][0]({ payload: { profile_id: 'first', exit_code: 1, stopped: true } });
    assert.equal(calls.includes('get_latest_crash_analysis'), false);
    assert.equal(state.launchStartedAtRef.current.size, 0);
    destroy();
    await settle();
    assert.equal([...environment.listeners.values()].every(listeners => listeners.size === 0), true);
});

function accountFixture() {
    const state = { savedAuth: { username: 'Old', uuid: 'old' }, loginState: 'idle', loginModalOpen: false,
        errorMessage: undefined, skinImgError: false };
    const settingsRef = { current: { accounts: [state.savedAuth], activeAccountUuid: 'old' } };
    const params = { settingsRef, loginWindowTitle: 'Sign in', get savedAuth() { return state.savedAuth; },
        updateSettings: update => { settingsRef.current = update(settingsRef.current); } };
    for (const key of Object.keys(state)) params['set' + key[0].toUpperCase() + key.slice(1)] = update => {
        state[key] = apply(state[key], update);
    };
    environment.currentWindow = { show: async () => {}, setFocus: async () => {} };
    return { state, params };
}

test('missing credentials, unreadable storage and recovery are distinct', async () => {
    const { useAuth } = await load('features/account/state/useAuth');
    const { value, destroy } = mount(() => useAuth(() => {}));
    environment.invoke = async () => null;
    await value.loadSavedAuth();
    assert.equal(value.loadFailed, false);
    environment.invoke = async () => { throw new Error('unreadable'); };
    await value.loadSavedAuth();
    assert.equal(value.authLoaded, true);
    assert.equal(value.loadFailed, true);
    environment.invoke = async () => ({ uuid: 'recovered' });
    await value.loadSavedAuth();
    assert.equal(value.loadFailed, false);
    assert.equal(value.savedAuth.uuid, 'recovered');
    destroy();
});

test('late sign-in completion cannot restore UI after logout; duplicate clicks do not start another login', async () => {
    const { useAccountActions } = await load('features/account/state/useAccountActions');
    const login = deferred();
    const calls = [];
    environment.invoke = async command => {
        calls.push(command);
        if (command === 'start_webview_login') return login.promise;
        if (command === 'get_saved_auth') return { username: 'Late', uuid: 'late' };
    };
    const { state, params } = accountFixture();
    const { value, destroy } = mount(() => useAccountActions(params));
    const pending = value.handleWebviewLogin();
    assert.equal(state.loginState, 'waiting');
    assert.equal(state.loginModalOpen, false);
    await value.handleWebviewLogin();
    assert.equal(calls.filter(command => command === 'start_webview_login').length, 1);
    await value.handleLogout();
    login.resolve({ username: 'Late', uuid: 'late' });
    await pending;
    assert.equal(state.savedAuth, null);
    assert.equal(state.loginModalOpen, false);
    assert.equal(state.loginState, 'idle');
    destroy();
});

test('account selection displays the backend snapshot, not caller-supplied account details', async () => {
    const { useAccountActions } = await load('features/account/state/useAccountActions');
    const snapshot = { username: 'Backend', uuid: 'selected' };
    environment.invoke = async command => command === 'get_saved_auth' ? snapshot : undefined;
    const { state, params } = accountFixture();
    const { value, destroy } = mount(() => useAccountActions(params));
    await value.handleSwitchAccount({ username: 'Untrusted display name', uuid: 'selected' });
    assert.deepEqual(state.savedAuth, snapshot);
    destroy();
});

test('sign-in waiting state resets after failure or user cancellation and permits retry', async () => {
    const { useAccountActions } = await load('features/account/state/useAccountActions');
    for (const failure of ['__user_cancelled__', 'provider unavailable']) {
        const login = deferred();
        let calls = 0;
        environment.invoke = async command => {
            if (command === 'start_webview_login') { calls++; return login.promise; }
        };
        const { state, params } = accountFixture();
        const visibility = [];
        environment.currentWindow.show = async () => visibility.push('show');
        environment.currentWindow.setFocus = async () => visibility.push('focus');
        const { value, destroy } = mount(() => useAccountActions(params));
        const pending = value.handleWebviewLogin();
        assert.equal(state.loginState, 'waiting');
        await value.handleWebviewLogin();
        assert.equal(calls, 1);
        login.reject(new Error(failure));
        await pending;
        assert.equal(state.loginState, failure === '__user_cancelled__' ? 'idle' : 'error');
        assert.deepEqual(visibility, ['show', 'focus']);
        const retry = value.handleWebviewLogin();
        assert.equal(calls, 2);
        await retry;
        destroy();
    }
});
