class AudioSettings {
  double masterVolume;
  bool micInjectionEnabled;
  String? virtualCableDevice;
  String? outputDevice;
  String? selectedOutputDeviceId;
  bool normalizationEnabled;
  double compressionRatio;
  double targetLufs;
  String? obsWebSocketUrl;
  bool obsMuteVodTrack;
  bool cloudSyncEnabled;
  String? lastSyncTime;
  String playbackMode; // 'interrupt' or 'overlap'
  double defaultVolume;
  bool micPassthroughEnabled;
  String? selectedInputDeviceId;
  bool monitorEnabled;
  double monitorVolume;
  String activeRoutingMode; // 'vbcable', 'sonar', 'manual'
  String? selectedMonitorDeviceId;
  List<String> extraMonitorDeviceIds;
  Map<String, double> extraMonitorVolumes;
  double miniPlayerOpacity;
  double micMonitorVolume;
  String? lastPlayedClipId;
  int lastPlayedPositionMs;
  bool setupCompleted;

  AudioSettings({
    this.masterVolume = 0.8,
    this.micInjectionEnabled = false,
    this.virtualCableDevice,
    this.outputDevice,
    this.selectedOutputDeviceId,
    this.normalizationEnabled = false,
    this.compressionRatio = 4.0,
    this.targetLufs = -16.0,
    this.obsWebSocketUrl,
    this.obsMuteVodTrack = false,
    this.cloudSyncEnabled = false,
    this.lastSyncTime,
    this.playbackMode = 'interrupt',
    this.defaultVolume = 0.8,
    this.micPassthroughEnabled = false,
    this.selectedInputDeviceId,
    this.monitorEnabled = true,
    this.monitorVolume = 0.8,
    this.activeRoutingMode = 'auto',
    this.selectedMonitorDeviceId,
    this.extraMonitorDeviceIds = const [],
    this.extraMonitorVolumes = const {},
    this.miniPlayerOpacity = 0.85,
    this.micMonitorVolume = 0.8,
    this.lastPlayedClipId,
    this.lastPlayedPositionMs = 0,
    this.setupCompleted = false,
  });

  Map<String, dynamic> toJson() => {
        'masterVolume': masterVolume,
        'micInjectionEnabled': micInjectionEnabled,
        'virtualCableDevice': virtualCableDevice,
        'outputDevice': outputDevice,
        'selectedOutputDeviceId': selectedOutputDeviceId,
        'normalizationEnabled': normalizationEnabled,
        'compressionRatio': compressionRatio,
        'targetLufs': targetLufs,
        'obsWebSocketUrl': obsWebSocketUrl,
        'obsMuteVodTrack': obsMuteVodTrack,
        'cloudSyncEnabled': cloudSyncEnabled,
        'lastSyncTime': lastSyncTime,
        'playbackMode': playbackMode,
        'defaultVolume': defaultVolume,
        'micPassthroughEnabled': micPassthroughEnabled,
        'selectedInputDeviceId': selectedInputDeviceId,
        'monitorEnabled': monitorEnabled,
        'monitorVolume': monitorVolume,
        'activeRoutingMode': activeRoutingMode,
        'selectedMonitorDeviceId': selectedMonitorDeviceId,
        'extraMonitorDeviceIds': extraMonitorDeviceIds,
        'extraMonitorVolumes': extraMonitorVolumes,
        'miniPlayerOpacity': miniPlayerOpacity,
        'micMonitorVolume': micMonitorVolume,
        'lastPlayedClipId': lastPlayedClipId,
        'lastPlayedPositionMs': lastPlayedPositionMs,
        'setupCompleted': setupCompleted,
      };

  factory AudioSettings.fromJson(Map<String, dynamic> json) => AudioSettings(
        masterVolume: (json['masterVolume'] as num?)?.toDouble() ?? 0.8,
        micInjectionEnabled: json['micInjectionEnabled'] as bool? ?? false,
        virtualCableDevice: json['virtualCableDevice'] as String?,
        outputDevice: json['outputDevice'] as String?,
        selectedOutputDeviceId: json['selectedOutputDeviceId'] as String?,
        normalizationEnabled: json['normalizationEnabled'] as bool? ?? false,
        compressionRatio:
            (json['compressionRatio'] as num?)?.toDouble() ?? 4.0,
        targetLufs: (json['targetLufs'] as num?)?.toDouble() ?? -16.0,
        obsWebSocketUrl: json['obsWebSocketUrl'] as String?,
        obsMuteVodTrack: json['obsMuteVodTrack'] as bool? ?? false,
        cloudSyncEnabled: json['cloudSyncEnabled'] as bool? ?? false,
        lastSyncTime: json['lastSyncTime'] as String?,
        playbackMode: json['playbackMode'] as String? ?? 'interrupt',
        defaultVolume: (json['defaultVolume'] as num?)?.toDouble() ?? 0.8,
        micPassthroughEnabled: json['micPassthroughEnabled'] as bool? ?? false,
        selectedInputDeviceId: json['selectedInputDeviceId'] as String?,
        monitorEnabled: json['monitorEnabled'] as bool? ?? true,
        monitorVolume: (json['monitorVolume'] as num?)?.toDouble() ?? 0.8,
        activeRoutingMode: json['activeRoutingMode'] as String? ?? 'auto',
        selectedMonitorDeviceId: json['selectedMonitorDeviceId'] as String?,
        extraMonitorDeviceIds: (json['extraMonitorDeviceIds'] as List?)?.cast<String>() ?? [],
        extraMonitorVolumes: (json['extraMonitorVolumes'] as Map?)?.map((k, v) => MapEntry(k as String, (v as num).toDouble())) ?? {},
        miniPlayerOpacity: (json['miniPlayerOpacity'] as num?)?.toDouble() ?? 0.85,
        micMonitorVolume: (json['micMonitorVolume'] as num?)?.toDouble() ?? 0.8,
        lastPlayedClipId: json['lastPlayedClipId'] as String?,
        lastPlayedPositionMs: (json['lastPlayedPositionMs'] as num?)?.toInt() ?? 0,
        setupCompleted: json['setupCompleted'] as bool? ?? false,
      );

  AudioSettings copyWith({
    double? masterVolume,
    bool? micInjectionEnabled,
    String? virtualCableDevice,
    String? outputDevice,
    String? selectedOutputDeviceId,
    bool? normalizationEnabled,
    double? compressionRatio,
    double? targetLufs,
    String? obsWebSocketUrl,
    bool? obsMuteVodTrack,
    bool? cloudSyncEnabled,
    String? lastSyncTime,
    String? playbackMode,
    double? defaultVolume,
    bool? micPassthroughEnabled,
    String? selectedInputDeviceId,
    bool? monitorEnabled,
    double? monitorVolume,
    String? activeRoutingMode,
    String? selectedMonitorDeviceId,
    List<String>? extraMonitorDeviceIds,
    Map<String, double>? extraMonitorVolumes,
    double? miniPlayerOpacity,
    double? micMonitorVolume,
    String? lastPlayedClipId,
    int? lastPlayedPositionMs,
    bool? setupCompleted,
  }) {
    return AudioSettings(
      masterVolume: masterVolume ?? this.masterVolume,
      micInjectionEnabled:
          micInjectionEnabled ?? this.micInjectionEnabled,
      virtualCableDevice: virtualCableDevice ?? this.virtualCableDevice,
      outputDevice: outputDevice ?? this.outputDevice,
      selectedOutputDeviceId: selectedOutputDeviceId ?? this.selectedOutputDeviceId,
      normalizationEnabled:
          normalizationEnabled ?? this.normalizationEnabled,
      compressionRatio: compressionRatio ?? this.compressionRatio,
      targetLufs: targetLufs ?? this.targetLufs,
      obsWebSocketUrl: obsWebSocketUrl ?? this.obsWebSocketUrl,
      obsMuteVodTrack: obsMuteVodTrack ?? this.obsMuteVodTrack,
      cloudSyncEnabled: cloudSyncEnabled ?? this.cloudSyncEnabled,
      lastSyncTime: lastSyncTime ?? this.lastSyncTime,
      playbackMode: playbackMode ?? this.playbackMode,
      defaultVolume: defaultVolume ?? this.defaultVolume,
      micPassthroughEnabled: micPassthroughEnabled ?? this.micPassthroughEnabled,
      selectedInputDeviceId: selectedInputDeviceId ?? this.selectedInputDeviceId,
      monitorEnabled: monitorEnabled ?? this.monitorEnabled,
      monitorVolume: monitorVolume ?? this.monitorVolume,
      activeRoutingMode: activeRoutingMode ?? this.activeRoutingMode,
      selectedMonitorDeviceId: selectedMonitorDeviceId ?? this.selectedMonitorDeviceId,
      extraMonitorDeviceIds: extraMonitorDeviceIds ?? this.extraMonitorDeviceIds,
      extraMonitorVolumes: extraMonitorVolumes ?? this.extraMonitorVolumes,
      miniPlayerOpacity: miniPlayerOpacity ?? this.miniPlayerOpacity,
      micMonitorVolume: micMonitorVolume ?? this.micMonitorVolume,
      lastPlayedClipId: lastPlayedClipId ?? this.lastPlayedClipId,
      lastPlayedPositionMs: lastPlayedPositionMs ?? this.lastPlayedPositionMs,
      setupCompleted: setupCompleted ?? this.setupCompleted,
    );
  }
}
