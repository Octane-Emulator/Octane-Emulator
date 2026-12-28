# How far the port is

Written by `.claude/skills/port-feature/coverage.py` from the emulator's own list of handlers. Do
not edit it by hand.

A header that is read here is not always a feature that is finished: what a subject leaves out is
under "Not here yet" in [ARCHITECTURE.md](ARCHITECTURE.md). Nor does this count what no client asks
for, such as wired, games and what happens by the clock.

**566 of 719** headers a client may send are read.

| Subject | Read | Of | Still to do |
|---|---:|---:|---|
| rooms/items | 36 | 55 | ChestClose, ChestOpen, ChestRequestLog, ChestSaveNotifications, ChestSaveOptions, ChestSaveSettings and 13 more |
| wired | 16 | 49 | GetWiredContractContents, UpdateWiredContract, WiredAddonShareSynchronize, WiredApplySetConditions, WiredArrayInspectionRequest, WiredArrayInspectionUpdate and 27 more |
| users | 45 | 45 |  |
| housekeeping | 34 | 34 |  |
| guilds | 33 | 33 |  |
| modtool | 33 | 33 |  |
| catalog | 26 | 29 | BuildersClubPlaceRoomItem, BuildersClubPlaceWallItem, BuildersClubQueryFurniCount |
| navigator | 28 | 29 | RoomNetworkOpenConnection |
| rooms/users | 25 | 26 | ClickUser |
| friends | 25 | 25 |  |
| rooms | 25 | 25 |  |
| collectibles | 23 | 23 |  |
| rooms/pets | 14 | 21 | BreedMonsterplants, CompostMonsterplant, ConfirmPetBreeding, PetSupplement, PetSupplement, StopBreeding and 1 more |
| catalog/marketplace | 17 | 17 |  |
| catalog/catalogadmin | 0 | 16 | CatalogAdminCreateOffer, CatalogAdminCreatePage, CatalogAdminDeleteOffer, CatalogAdminDeletePage, CatalogAdminLoadOffer, CatalogAdminLoadPage and 10 more |
| hotelview | 14 | 14 |  |
| quests | 14 | 14 |  |
| guilds/forums | 12 | 12 |  |
| guides | 0 | 11 | GuideCancelHelpRequest, GuideCloseHelpRequest, GuideHandleHelpRequest, GuideInviteUser, GuideRecommendHelper, GuideReportHelper and 5 more |
| inventory | 10 | 10 |  |
| furnieditor | 0 | 9 | FurniEditorBySprite, FurniEditorDelete, FurniEditorDetail, FurniEditorImportText, FurniEditorInteractions, FurniEditorRevertFurnidata and 3 more |
| trading | 9 | 9 |  |
| gamecenter | 0 | 8 | GameCenter, GameCenterCheckDirectoryStatus, GameCenterJoinGame, GameCenterLeaveGame, GameCenterLoadGame, GameCenterRequestAccountStatus and 2 more |
| habbicons | 8 | 8 |  |
| rooms/competition | 0 | 8 | CompetitionRoomsSearch, ForwardToACompetitionRoom, ForwardToASubmittableRoom, ForwardToRandomCompetitionRoom, GetIsUserPartOfCompetition, RoomCompetitionInit and 2 more |
| catalog/catalogadmin/studio | 0 | 7 | CatalogStudioDocumentApply, CatalogStudioDocumentDryRun, CatalogStudioExport, CatalogStudioLoadHistory, CatalogStudioOpenSession, CatalogStudioUndo and 1 more |
| communitygoals | 7 | 7 |  |
| handshake | 5 | 7 | CompleteDiffieHandshake, InitDiffieHandshake |
| quests/admin | 7 | 7 |  |
| rooms/bots | 5 | 7 | BotDialogueChoose, BotDialogueOpen |
| soundboard | 7 | 7 |  |
| camera | 6 | 6 |  |
| inventory/prefixes | 6 | 6 |  |
| crafting | 5 | 5 |  |
| rooms/items/jukebox | 5 | 5 |  |
| wheel | 5 | 5 |  |
| catalog/recycler | 4 | 4 |  |
| helper | 4 | 4 |  |
| mentions | 4 | 4 |  |
| rooms/promotions | 4 | 4 |  |
| traxeditor | 0 | 4 | TraxEditorBuySong, TraxEditorDeleteSong, TraxEditorRequestSongs, TraxEditorSaveSong |
| wiredofficial | 0 | 4 | CinematicSpeechCompleted, GetWiredGroups, SkipCameraControl, WiredContextMenuClick |
| wiredui | 0 | 4 | WiredUIClose, WiredUIGetConfiguration, WiredUIInput, WiredUIUpdateConfiguration |
| earnings | 3 | 3 |  |
| floorplaneditor | 3 | 3 |  |
| guardians | 0 | 3 | GuardianAcceptRequest, GuardianNoUpdatesWanted, GuardianVote |
| inventory/nickicons | 3 | 3 |  |
| inventory/pets | 1 | 3 | GetPetRetirementPrice, RetirePet |
| polls | 3 | 3 |  |
| rooms/items/rentable | 3 | 3 |  |
| rooms/items/rentablespace | 3 | 3 |  |
| rooms/items/youtube | 3 | 3 |  |
| rooms/youtube | 0 | 3 | YouTubeRoomPlay, YouTubeRoomSettings, YouTubeRoomWatching |
| unknown | 2 | 3 | UnknownEvent1 |
| ambassadors | 2 | 2 |  |
| catalog/specialitems | 2 | 2 |  |
| discord | 2 | 2 |  |
| events/calendar | 2 | 2 |  |
| hotelway | 2 | 2 |  |
| inventory/furni | 2 | 2 |  |
| rooms/raidprotection | 0 | 2 | GetRaidProtectionSettings, SaveRaidProtectionSettings |
| translation | 0 | 2 | TranslationLanguagesRequest, TranslationTextRequest |
| users/namechange | 2 | 2 |  |
| achievements | 1 | 1 |  |
| hotlooks | 1 | 1 |  |
| notifications | 1 | 1 |  |
| plugins | 0 | 1 | PluginChannelAction |
| rarevalues | 1 | 1 |  |
| rooms/items/lovelock | 1 | 1 |  |
| selfdonation | 1 | 1 |  |
| users/firstlogin | 1 | 1 |  |
