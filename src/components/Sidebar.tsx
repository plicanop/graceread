import type { PageId } from "../types";

interface SidebarProps {
  activePage: PageId;
  onNavigate: (page: PageId) => void;
}

const NAV_ITEMS: Array<{ id: PageId; label: string; icon: string }> = [
  {
    id: "library",
    label: "Library",
    icon: "M4 5.5h6.5a2 2 0 0 1 2 2V20a1.7 1.7 0 0 0-1.7-1.7H4Zm16 0h-6.5a2 2 0 0 0-2 2V20a1.7 1.7 0 0 1 1.7-1.7H20Z",
  },
  {
    id: "reader",
    label: "Reader",
    icon: "M5 4.5h11a2 2 0 0 1 2 2V20H7a2 2 0 0 1-2-2Zm13 2h1a1.5 1.5 0 0 1 1.5 1.5v10A1.5 1.5 0 0 1 19 19.5M8 8.5h6M8 12h6",
  },
  {
    id: "chat",
    label: "Chat",
    icon: "M4.5 5.5h15v10h-8l-4.5 3.5v-3.5h-2.5Zm4 3.5h7M8.5 12h4.5",
  },
  {
    id: "settings",
    label: "Settings",
    icon: "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7Zm0-5v2m0 13v2M3.5 12h2m13 0h2M5.99 5.99l1.42 1.42m9.18 9.18 1.42 1.42m0-12.02-1.42 1.42m-9.18 9.18-1.42 1.42",
  },
];

export default function Sidebar({ activePage, onNavigate }: SidebarProps) {
  return (
    <aside className="sidebar">
      <div className="sidebar-brand">
        <span className="brand-mark" aria-hidden="true">
          G
        </span>
        <span className="brand-name">GraceRead</span>
      </div>

      <nav className="sidebar-nav" aria-label="Main navigation">
        {NAV_ITEMS.map((item) => (
          <button
            key={item.id}
            type="button"
            className="nav-item"
            aria-current={activePage === item.id ? "page" : undefined}
            onClick={() => onNavigate(item.id)}
          >
            <svg
              className="nav-icon"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.5"
              strokeLinecap="square"
              strokeLinejoin="miter"
              aria-hidden="true"
            >
              <path d={item.icon} />
            </svg>
            <span>{item.label}</span>
          </button>
        ))}
      </nav>
    </aside>
  );
}
