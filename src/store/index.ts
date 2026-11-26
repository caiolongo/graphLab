import { create } from "zustand";
import {
  ipc,
  type AppInfo,
  type DataSource,
  type DataSourceInput,
  type QueryInput,
  type SavedQuery,
} from "../ipc";

interface AppStore {
  info: AppInfo | null;
  datasources: DataSource[];
  queries: SavedQuery[];
  loaded: boolean;

  load: () => Promise<void>;
  saveDatasource: (input: DataSourceInput) => Promise<DataSource>;
  deleteDatasource: (id: string) => Promise<void>;
  saveQuery: (input: QueryInput) => Promise<SavedQuery>;
  deleteQuery: (id: string) => Promise<void>;
}

export const useApp = create<AppStore>((set, get) => ({
  info: null,
  datasources: [],
  queries: [],
  loaded: false,

  load: async () => {
    const [info, datasources, queries] = await Promise.all([
      ipc.appInfo(),
      ipc.datasourceList(),
      ipc.queryList(),
    ]);
    set({ info, datasources, queries, loaded: true });
  },

  saveDatasource: async (input) => {
    const saved = await ipc.datasourceSave(input);
    set({ datasources: await ipc.datasourceList() });
    return saved;
  },

  deleteDatasource: async (id) => {
    await ipc.datasourceDelete(id);
    // apagar a conexão apaga as queries dela no backend
    const [datasources, queries] = await Promise.all([
      ipc.datasourceList(),
      ipc.queryList(),
    ]);
    set({ datasources, queries });
  },

  saveQuery: async (input) => {
    const saved = await ipc.querySave(input);
    set({ queries: await ipc.queryList() });
    return saved;
  },

  deleteQuery: async (id) => {
    await ipc.queryDelete(id);
    set({ queries: get().queries.filter((q) => q.id !== id) });
  },
}));
