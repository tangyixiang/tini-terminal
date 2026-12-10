import React from 'react';
import { History, MessageSquarePlus, Trash2, X } from 'lucide-react';
import type { ChatConversationSummary } from '../../types';
import type { ThemeConfig } from '../../types/theme';

interface AgentHistoryPanelProps {
  theme: ThemeConfig;
  conversations: ChatConversationSummary[];
  activeConversationId: string | null;
  isThinking: boolean;
  onSelect: (conversationId: string) => void;
  onNewConversation: () => void;
  onDelete: (conversationId: string) => void;
  onClose: () => void;
}

function formatConversationTime(ts: number): string {
  if (!ts) return '';
  const d = new Date(ts);
  const now = new Date();
  const pad = (n: number) => String(n).padStart(2, '0');
  const isSameDay =
    d.getFullYear() === now.getFullYear() &&
    d.getMonth() === now.getMonth() &&
    d.getDate() === now.getDate();
  if (isSameDay) {
    return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }
  return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export const AgentHistoryPanel: React.FC<AgentHistoryPanelProps> = ({
  theme,
  conversations,
  activeConversationId,
  isThinking,
  onSelect,
  onNewConversation,
  onDelete,
  onClose,
}) => {
  return (
    <div
      className="border-b flex flex-col shrink-0 max-h-[260px]"
      style={{
        backgroundColor: theme.ui.cardBg,
        borderColor: theme.ui.border,
      }}
    >
      <div
        className="h-8 px-3 border-b flex items-center justify-between text-[11px] shrink-0"
        style={{
          backgroundColor: theme.ui.headerBg,
          borderColor: theme.ui.border,
          color: theme.ui.textMuted,
        }}
      >
        <div className="flex items-center gap-1.5 font-medium" style={{ color: theme.ui.text }}>
          <History className="w-3.5 h-3.5" style={{ color: theme.ui.accent }} />
          <span>对话历史</span>
          <span className="font-mono text-[10px] opacity-65">({conversations.length})</span>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            disabled={isThinking}
            onClick={onNewConversation}
            className="px-1.5 py-0.5 rounded text-[10px] font-medium flex items-center gap-1 cursor-pointer hover:opacity-100 opacity-80 disabled:opacity-35 transition-opacity border"
            style={{
              backgroundColor: theme.ui.hoverBg,
              borderColor: theme.ui.border,
              color: theme.ui.text,
            }}
            title="开启新对话"
          >
            <MessageSquarePlus className="w-3 h-3" />
            <span>新建</span>
          </button>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded cursor-pointer hover:opacity-100 opacity-60 transition-opacity"
            style={{ color: theme.ui.text }}
            title="关闭历史列表"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
        {conversations.length === 0 ? (
          <div
            className="py-6 text-center text-[11px]"
            style={{ color: theme.ui.textMuted }}
          >
            暂无历史对话
          </div>
        ) : (
          conversations.map((conv) => {
            const isActive = conv.id === activeConversationId;
            const deleteDisabled = isThinking && isActive;
            return (
              <div
                key={conv.id}
                onClick={() => {
                  if (isThinking) return;
                  onSelect(conv.id);
                }}
                className={`group flex items-center justify-between gap-2 px-2.5 py-1.5 rounded border text-xs transition-colors ${
                  isThinking ? 'cursor-not-allowed opacity-70' : 'cursor-pointer'
                }`}
                style={{
                  backgroundColor: isActive ? theme.ui.hoverBg : 'transparent',
                  borderColor: isActive ? theme.ui.accent : 'transparent',
                  color: theme.ui.text,
                }}
                title={conv.title}
              >
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[11px] font-medium">{conv.title}</div>
                  <div
                    className="flex items-center gap-2 text-[10px] font-mono mt-0.5"
                    style={{ color: theme.ui.textMuted }}
                  >
                    <span>{conv.message_count} 条消息</span>
                    <span>{formatConversationTime(conv.updated_at)}</span>
                  </div>
                </div>
                <button
                  type="button"
                  disabled={deleteDisabled}
                  onClick={(e) => {
                    e.stopPropagation();
                    if (deleteDisabled) return;
                    onDelete(conv.id);
                  }}
                  className="p-1 rounded cursor-pointer opacity-0 group-hover:opacity-75 hover:!opacity-100 hover:text-red-400 disabled:opacity-20 transition-opacity shrink-0"
                  style={{ color: theme.ui.textMuted }}
                  title={deleteDisabled ? '任务执行中，无法删除当前对话' : '删除该对话'}
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
