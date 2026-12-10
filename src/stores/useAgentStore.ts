import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import type {
  AgentExecutionMode,
  ChatConversationSummary,
  ChatMessage,
  PermissionMode,
  SessionAgentState,
  ToolCallItem,
} from '../types';

const EXEC_MODE_KEY = 'tini_terminal_agent_exec_mode';
const ATTACH_CTX_KEY = 'tini_terminal_agent_attach_ctx';

function readExecMode(): AgentExecutionMode {
  if (typeof localStorage === 'undefined') return 'isolated';
  const v = localStorage.getItem(EXEC_MODE_KEY);
  return v === 'pty' ? 'pty' : 'isolated';
}

function readAttachCtx(): boolean {
  if (typeof localStorage === 'undefined') return true;
  const v = localStorage.getItem(ATTACH_CTX_KEY);
  return v === null ? true : v === 'true';
}

export const createDefaultSessionState = (): SessionAgentState => ({
  conversationId: null,
  messages: [],
  isThinking: false,
  pendingToolCall: null,
  approvalResolver: null,
});

function deriveConversationTitle(messages: ChatMessage[]): string {
  const firstUser = messages.find((m) => m.role === 'user' && m.content.trim().length > 0);
  const raw = firstUser?.content || messages[0]?.content || '';
  const singleLine = raw.replace(/\s+/g, ' ').trim();
  if (!singleLine) return '新对话';
  return singleLine.length > 36 ? `${singleLine.slice(0, 36)}...` : singleLine;
}

function createConversationId(): string {
  return `conv-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

interface AgentState {
  permissionMode: PermissionMode;
  executionMode: AgentExecutionMode;
  attachTerminalContext: boolean;
  sessions: Record<string, SessionAgentState>;
  loadedKeys: Record<string, boolean>;
  conversationsByScope: Record<string, ChatConversationSummary[]>;

  setPermissionMode: (mode: PermissionMode) => void;
  setExecutionMode: (mode: AgentExecutionMode) => void;
  setAttachTerminalContext: (enabled: boolean) => void;
  getSessionState: (tabId: string) => SessionAgentState;
  addMessage: (tabId: string, msg: ChatMessage) => void;
  updateLastMessage: (tabId: string, updater: (msg: ChatMessage) => ChatMessage) => void;
  setIsThinking: (tabId: string, thinking: boolean) => void;
  setPendingApproval: (
    tabId: string,
    toolCall: ToolCallItem | null,
    resolver: ((allowed: boolean) => void) | null
  ) => void;
  respondApproval: (tabId: string, allowed: boolean) => void;
  clearMessages: (tabId: string, persistKey?: string) => void;
  removeSession: (tabId: string) => void;
  fetchConversations: (scopeKey: string) => Promise<ChatConversationSummary[]>;
  loadHistory: (tabId: string, persistKey: string) => Promise<void>;
  selectConversation: (tabId: string, conversationId: string) => Promise<void>;
  startNewConversation: (tabId: string) => void;
  deleteConversation: (scopeKey: string, conversationId: string) => Promise<void>;
  persistHistory: (tabId: string, persistKey: string) => Promise<void>;
}

export const useAgentStore = create<AgentState>((set, get) => ({
  permissionMode: 'ask',
  executionMode: readExecMode(),
  attachTerminalContext: readAttachCtx(),
  sessions: {},
  loadedKeys: {},
  conversationsByScope: {},

  setPermissionMode: (mode: PermissionMode) => {
    set({ permissionMode: mode });
  },

  setExecutionMode: (mode: AgentExecutionMode) => {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(EXEC_MODE_KEY, mode);
    }
    set({ executionMode: mode });
  },

  setAttachTerminalContext: (enabled: boolean) => {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(ATTACH_CTX_KEY, String(enabled));
    }
    set({ attachTerminalContext: enabled });
  },

  getSessionState: (tabId: string): SessionAgentState => {
    return get().sessions[tabId] || createDefaultSessionState();
  },

  addMessage: (tabId: string, msg: ChatMessage) => {
    set((state) => {
      const prev = state.sessions[tabId] || createDefaultSessionState();
      return {
        sessions: {
          ...state.sessions,
          [tabId]: {
            ...prev,
            messages: [...prev.messages, msg],
          },
        },
      };
    });
  },

  updateLastMessage: (tabId: string, updater: (msg: ChatMessage) => ChatMessage) => {
    set((state) => {
      const prev = state.sessions[tabId];
      if (!prev || prev.messages.length === 0) return state;
      const updated = [...prev.messages];
      const lastIndex = updated.length - 1;
      updated[lastIndex] = updater(updated[lastIndex]);
      return {
        sessions: {
          ...state.sessions,
          [tabId]: {
            ...prev,
            messages: updated,
          },
        },
      };
    });
  },

  setIsThinking: (tabId: string, thinking: boolean) => {
    set((state) => {
      const prev = state.sessions[tabId] || createDefaultSessionState();
      return {
        sessions: {
          ...state.sessions,
          [tabId]: {
            ...prev,
            isThinking: thinking,
          },
        },
      };
    });
  },

  setPendingApproval: (tabId, toolCall, resolver) => {
    set((state) => {
      const prev = state.sessions[tabId] || createDefaultSessionState();
      if (prev.approvalResolver && prev.approvalResolver !== resolver) {
        prev.approvalResolver(false);
      }
      return {
        sessions: {
          ...state.sessions,
          [tabId]: {
            ...prev,
            pendingToolCall: toolCall,
            approvalResolver: resolver,
          },
        },
      };
    });
  },

  respondApproval: (tabId: string, allowed: boolean) => {
    const session = get().sessions[tabId];
    if (session?.approvalResolver) {
      session.approvalResolver(allowed);
    }
    set((state) => {
      const prev = state.sessions[tabId];
      if (!prev) return state;
      return {
        sessions: {
          ...state.sessions,
          [tabId]: {
            ...prev,
            pendingToolCall: null,
            approvalResolver: null,
          },
        },
      };
    });
  },

  clearMessages: (tabId: string, persistKey?: string) => {
    const activeConvId = get().sessions[tabId]?.conversationId || null;
    set((state) => {
      const prev = state.sessions[tabId];
      if (!prev) return state;
      return {
        sessions: {
          ...state.sessions,
          [tabId]: {
            ...prev,
            conversationId: null,
            messages: [],
            pendingToolCall: null,
            approvalResolver: null,
          },
        },
      };
    });
    if (activeConvId && persistKey) {
      get().deleteConversation(persistKey, activeConvId).catch(() => {});
    } else if (persistKey && window.__TAURI_INTERNALS__) {
      invoke('clear_chat_history', { sessionKey: persistKey }).catch(() => {});
    }
  },

  removeSession: (tabId: string) => {
    set((state) => {
      if (!state.sessions[tabId]) return state;
      const { [tabId]: _, ...rest } = state.sessions;
      const { [tabId]: __, ...restLoaded } = state.loadedKeys;
      return { sessions: rest, loadedKeys: restLoaded };
    });
  },

  fetchConversations: async (scopeKey: string) => {
    if (!window.__TAURI_INTERNALS__ || !scopeKey) return [];
    try {
      const list = await invoke<ChatConversationSummary[]>('list_chat_conversations', {
        scopeKey,
        limit: 50,
      });
      const safeList = Array.isArray(list) ? list : [];
      set((state) => ({
        conversationsByScope: {
          ...state.conversationsByScope,
          [scopeKey]: safeList,
        },
      }));
      return safeList;
    } catch {
      return [];
    }
  },

  loadHistory: async (tabId: string, persistKey: string) => {
    if (!window.__TAURI_INTERNALS__ || !persistKey) return;
    const conversations = await get().fetchConversations(persistKey);
    if (get().loadedKeys[tabId]) return;
    set((state) => ({ loadedKeys: { ...state.loadedKeys, [tabId]: true } }));

    const latest = conversations[0];
    if (!latest) return;

    const current = get().sessions[tabId];
    if (current && current.messages.length > 0) return;

    await get().selectConversation(tabId, latest.id);
  },

  selectConversation: async (tabId: string, conversationId: string) => {
    if (!window.__TAURI_INTERNALS__ || !conversationId) return;
    try {
      const rows = await invoke<string[]>('load_chat_history', {
        sessionKey: conversationId,
        limit: 60,
      });
      const parsed: ChatMessage[] = [];
      for (const raw of rows || []) {
        try {
          const msg = JSON.parse(raw) as ChatMessage;
          if (msg && msg.id && msg.role) parsed.push(msg);
        } catch {}
      }
      set((state) => {
        const prev = state.sessions[tabId] || createDefaultSessionState();
        if (prev.approvalResolver) {
          prev.approvalResolver(false);
        }
        return {
          sessions: {
            ...state.sessions,
            [tabId]: {
              ...prev,
              conversationId,
              messages: parsed,
              pendingToolCall: null,
              approvalResolver: null,
            },
          },
        };
      });
    } catch {}
  },

  startNewConversation: (tabId: string) => {
    set((state) => {
      const prev = state.sessions[tabId] || createDefaultSessionState();
      if (prev.approvalResolver) {
        prev.approvalResolver(false);
      }
      return {
        sessions: {
          ...state.sessions,
          [tabId]: {
            ...prev,
            conversationId: null,
            messages: [],
            pendingToolCall: null,
            approvalResolver: null,
          },
        },
      };
    });
  },

  deleteConversation: async (scopeKey: string, conversationId: string) => {
    if (!conversationId) return;
    if (window.__TAURI_INTERNALS__) {
      try {
        await invoke('delete_chat_conversation', { conversationId });
      } catch {
        return;
      }
    }
    set((state) => {
      const nextSessions: Record<string, SessionAgentState> = {};
      for (const [tid, sess] of Object.entries(state.sessions)) {
        if (sess.conversationId === conversationId) {
          nextSessions[tid] = {
            ...sess,
            conversationId: null,
            messages: [],
            pendingToolCall: null,
            approvalResolver: null,
          };
        } else {
          nextSessions[tid] = sess;
        }
      }
      const prevList = state.conversationsByScope[scopeKey] || [];
      return {
        sessions: nextSessions,
        conversationsByScope: {
          ...state.conversationsByScope,
          [scopeKey]: prevList.filter((c) => c.id !== conversationId),
        },
      };
    });
  },

  persistHistory: async (tabId: string, persistKey: string) => {
    if (!window.__TAURI_INTERNALS__ || !persistKey) return;
    const session = get().sessions[tabId];
    if (!session || session.messages.length === 0) return;

    let conversationId = session.conversationId;
    if (!conversationId) {
      conversationId = createConversationId();
      set((state) => {
        const cur = state.sessions[tabId];
        if (!cur) return state;
        return {
          sessions: {
            ...state.sessions,
            [tabId]: {
              ...cur,
              conversationId,
            },
          },
        };
      });
    }

    const recentMessages = session.messages.slice(-60);
    const existingSummary = (get().conversationsByScope[persistKey] || []).find(
      (c) => c.id === conversationId
    );
    const now = Date.now();
    const conversation: ChatConversationSummary = {
      id: conversationId,
      scope_key: persistKey,
      title: deriveConversationTitle(recentMessages),
      message_count: recentMessages.length,
      created_at: existingSummary?.created_at || recentMessages[0]?.timestamp || now,
      updated_at: now,
    };

    const records = recentMessages.map((m) => ({
      id: m.id,
      session_key: conversationId,
      payload_json: JSON.stringify(m),
      created_at: m.timestamp || now,
    }));

    try {
      await invoke('save_chat_conversation', {
        conversation,
        messages: records,
      });
      set((state) => {
        const prevList = state.conversationsByScope[persistKey] || [];
        const filtered = prevList.filter((c) => c.id !== conversationId);
        return {
          conversationsByScope: {
            ...state.conversationsByScope,
            [persistKey]: [conversation, ...filtered].slice(0, 50),
          },
        };
      });
    } catch {}
  },
}));
