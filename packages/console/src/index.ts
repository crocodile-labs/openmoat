// @openmoat/console: OpenMoat's console, for the local console of `openmoat serve` and
// for OpenMoat Cloud. Load `@openmoat/ui` and `@openmoat/console/console.css` once on the
// page, then render <ConsoleApp> inside your React Router.

import './console.css';

export { ConsoleApp } from './ConsoleApp';
export type { ConsoleAppProps, ExtraRoute } from './ConsoleApp';
export { ConsoleShell } from './shell/ConsoleShell';
export type {
  ConsoleShellProps,
  ConsoleUser,
  NavBadge,
  ShellElevation,
  ShellLinks,
  ShellPermission,
  ThemeChoice,
  Workspace,
  WorkspaceMarkTone,
} from './shell/ConsoleShell';
export { WorkspaceMark } from './shell/WorkspaceMenu';
export { useWorkspaceMenu } from './shell/menuControl';
export type { WorkspaceMenuControl } from './shell/menuControl';
export { INBOX_PATH, NAV, PAGES, entryById, navFor, sectionEntries } from './shell/nav';
export type { NavAvailability, NavEntry, NavFolder, NavItem, NavOptions, NavSection, NavSectionId } from './shell/nav';
export { documentTitle, pageLabel, titleNames, titleProduct } from './shell/title';
export type { TitleParts } from './shell/title';
export { BRAND_TOKENS, BrandLogo, defaultBrand, resolveBrand } from './brand';
export type { BrandColor, BrandLink, BrandLogoImage, ConsoleBrand, ResolvedBrand } from './brand';
export { externalHref, sameOriginHref } from './lib/href';

export { CONSOLE_ERROR_KINDS, ConsoleDataError, conflictOf, errorKind, reasonOf } from './data/ConsoleData';
export type { ConflictDetails, ConsoleData, ConsoleDataErrorKind, CreateOptions, EditOptions, RequestOptions, StreamStatus, Unsubscribe } from './data/ConsoleData';
export type * from './data/types';
export { createSampleData, SAMPLE_START } from './data/sample/createSampleData';
export type { SampleData, SampleOptions, SampleScenario } from './data/sample/createSampleData';
export { createLocalData, filterParams, kindOfStatus, overviewOf, protectionOf } from './data/local/createLocalData';
export type { LocalDataOptions } from './data/local/createLocalData';
export { readToken } from './data/local/token';
export type { TokenPage } from './data/local/token';
export { CacheScopeContext, ConsoleDataContext, consoleKeys, OVERVIEW_SETUP_POLL_MS } from './data/hooks';
export type { CacheScope, ConsoleKeys, ConsoleMutation } from './data/hooks';

export { CLOUD_CAPABILITIES, CLOUD_ONLY, LOCAL_CAPABILITIES, ConsoleConfigContext, capabilitiesFor, hostHref, hostTemplateHref } from './lib/config';
export type { ConsoleAction, ConsoleCapabilities, ConsoleConfig, ConsoleMode, FindingsTab } from './lib/config';
export { FindingsTabs } from './components/FindingsTabs';

// The screens themselves are in '@openmoat/console/screens', so this entry keeps each
// one in its own lazily loaded chunk.

// The building blocks, for a host's own pages inside the shell. One component per job
// (the product standard): Button, Dialog, Menu, Picker and Select, Tabs (TabsLine,
// TabsFilter), Badge and StatusDot, Card, DetailRows, EmptyState, Toast, Drawer,
// DataTable, SearchField and FilterChip. A host never draws its own copy of one.
export { Banner } from './components/Banner';
export { Button } from './components/Button';
export type { ButtonProps, ButtonSize, ButtonVariant } from './components/Button';
export { Card } from './components/Card';
export type { CardProps } from './components/Card';
export { CommandBox } from './components/CommandBox';
export { CommandPalette } from './components/CommandPalette';
export type { CommandPaletteProps, PaletteGroup, PaletteItem } from './components/CommandPalette';
export { DataTable } from './components/DataTable';
export type { Column, DataTableProps } from './components/DataTable';
export { DefinitionList } from './components/DefinitionList';
export type { Definition } from './components/DefinitionList';
export { FilterSelect, SearchBox, SearchField } from './components/Filters';
export { Picker, placeList } from './components/Picker';
export type { PickerOption, PickerProps } from './components/Picker';
export { SubMenu } from './components/SubMenu';
export type { SubMenuItem, SubMenuProps } from './components/SubMenu';
export { Toast, ToastStack } from './components/Toast';
export type { ToastProps, ToastTone } from './components/Toast';
export { VerdictBar } from './components/charts/VerdictBar';
export { Avatar, Callout, CmdBox, CmdInline, DetailRows, Dialog, DialogActions, Drawer, FilterChip, IconTile, KpiStrip, Kv, LoadingRows, NoAccess, Panel, Person, PlanGate, QuietAction, RowsCard, Seg, Select, StateBlock, StatusDot, TabsFilter, TabsLine, TopBarActions, avatarFill, initialsOf, markFill, useTrail } from './components/Parts';
export type { DetailLabelWidth, DetailRow, DialogProps, DialogSize, DialogWidth } from './components/Parts';
export { usePresence } from './lib/presence';
export type { Presence } from './lib/presence';
// The console's icons (one stroke set, 24×24): `<Icon name="plus" />`, or `ICON` for the paths.
export { ICON, Icon } from './shell/icons';
export type { IconName } from './shell/icons';
export { PlannedButton, PlannedTag } from './components/Planned';
export type { BreadcrumbMode, Crumb, KpiCell, PartTone, SegChoice } from './components/Parts';
export { useProduct } from './brand';
export { ConflictNotice } from './components/ConflictNotice';
export type { ConflictNoticeProps } from './components/ConflictNotice';
export { KpiTile } from './components/KpiTile';
export { Menu } from './components/Menu';
export type { MenuEntry, MenuItem, MenuProps, MenuSeparator, MenuSubmenu } from './components/Menu';
export { PageHeader } from './components/PageHeader';
export { Badge, Pill, RuleTag, ToBuild, VerdictPill } from './components/Pill';
export { RadioCards } from './components/RadioCards';
export { EmptyState, ErrorBoundary, ErrorState } from './components/States';
export type { EmptyStateProps } from './components/States';
export { Toggle } from './components/Toggle';
export * as format from './lib/format';
