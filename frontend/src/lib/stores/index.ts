export {
  initLibraryService,
  getLibraryService,
  libraryState,
  getFilters,
  setFilters,
  getFilteredLibraries,
  loadLibraries,
  loadLibraryDetail,
  loadInstrument,
  unloadActiveInstrument,
  addLibraryDir,
  removeLibrary,
  searchInstruments,
  refreshCovers,
  // Re-exportado de instrumentStore para conveniência
  getActiveInstrument,
  getActiveDefinition,
} from './libraryStore.ts';

export {
  instrumentState,
  initInstrumentService,
  getInstrumentService,
  unloadInstrument,
  getActiveInstrument,
  getActiveDefinition,
  selectBrowserProvider,
  selectBrowserLibrary,
  isBrowserProvider,
} from './instrumentStore.ts';
