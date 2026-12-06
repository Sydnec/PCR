// Généré par `UPDATE_TYPES=1 cargo test -p pcr-web types` depuis crates/pcr-web/src/api/types.rs : ne pas éditer.

export type User = { 
/**
 * Un identifiant Discord, en chaîne : il dépasse la précision des nombres de JS.
 */
id: string, username: string, avatar: string | null, admin: boolean, };

export type Ball = { key: string, label: string, emoji: string, image: string | null, count: number, };

export type Form = { key: string, name: string, icon: string, sprite: string, };

export type Individual = { id: number, speciesId: number, shiny: boolean, 
/**
 * `M`, `F`, ou rien.
 */
sex: string | null, form: Form | null, ball: string | null, origin: string, fertile: boolean, 
/**
 * Le dernier de son espèce : lui seul ne peut pas partir.
 */
last: boolean, locked: boolean, obtainedAt: number, nickname: string | null, showcased: boolean, };

export type Me = { user: User, balance: number, balls: Array<Ball>, 
/**
 * L'œuf en couvaison (`egg_json`), ou `null`.
 */
egg: Record<string, unknown> | null, 
/**
 * La boutique a des balls en vente.
 */
shop: boolean, };
