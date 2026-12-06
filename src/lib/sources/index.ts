import type { ProviderId } from "../api";
import { gamebanana } from "./gamebanana";
import type { ModProvider } from "./types";

/** Every mod source the store can browse. Add new sites here. */
export const providers: Record<ProviderId, ModProvider> = { gamebanana };
export const providerList: ModProvider[] = [gamebanana];
export * from "./types";
