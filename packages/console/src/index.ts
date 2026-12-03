// @openmoat/console: OpenMoat's console, for the local console of `openmoat serve` and
// for OpenMoat Cloud. Load `@openmoat/ui` and `@openmoat/console/console.css` once on the
// page, then render <ConsoleApp> inside your React Router.

import './console.css';

export { ConsoleApp } from './ConsoleApp';
export type { ConsoleAppProps, ExtraRoute } from './ConsoleApp';
export { ConsoleShell } from './shell/ConsoleShell';
export type { ConsoleShellProps, ConsoleUser, Workspace } from './shell/ConsoleShell';
export { NAV, navFor } from './shell/nav';
export type { ExtraNavItem, NavEntry, NavSection, NavSectionId } from './shell/nav';

export { ConsoleDataError, errorKind } from './data/ConsoleData';
export type { ConsoleData, ConsoleDataErrorKind, RequestOptions, Unsubscribe } from './data/ConsoleData';
export type * from './data/types';
export { createSampleData, SAMPLE_START } from './data/sample/createSampleData';
export type { SampleData, SampleOptions, SampleScenario } from './data/sample/createSampleData';
export { ConsoleDataContext, keys as queryKeys } from './data/hooks';

export { CLOUD_CAPABILITIES, LOCAL_CAPABILITIES, ConsoleConfigContext } from './lib/config';
export type { ConsoleAction, ConsoleCapabilities, ConsoleConfig, ConsoleMode } from './lib/config';

// The screens themselves are in '@openmoat/console/screens', so this entry keeps each
// one in its own lazily loaded chunk.

// The building blocks, for a host's own pages inside the shell.
export { Banner } from './components/Banner';
export { Button } from './components/Button';
export type { ButtonProps, ButtonVariant } from './components/Button';
export { Card } from './components/Card';
export { CommandBox } from './components/CommandBox';
export { CommandPalette } from './components/CommandPalette';
export { DataTable } from './components/DataTable';
export type { Column, DataTableProps } from './components/DataTable';
export { DefinitionList } from './components/DefinitionList';
export { Chips, RangeGroup, SearchBox, Tabs } from './components/Filters';
export { KpiTile } from './components/KpiTile';
export { Menu } from './components/Menu';
export { PageHeader } from './components/PageHeader';
export { Pill, RuleTag, ToBuild, VerdictPill } from './components/Pill';
export { RadioCards } from './components/RadioCards';
export { EmptyState, ErrorBoundary, ErrorState } from './components/States';
export { Toggle } from './components/Toggle';
export * as format from './lib/format';
