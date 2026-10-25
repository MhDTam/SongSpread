import 'package:hotkey_manager/hotkey_manager.dart';

class GlobalHotkeys {
  final HotKey? playPause;
  final HotKey? nextClip;
  final HotKey? previousClip;
  final HotKey? monitorVolumeUp;
  final HotKey? monitorVolumeDown;
  final HotKey? masterVolumeUp;
  final HotKey? masterVolumeDown;

  const GlobalHotkeys({
    this.playPause,
    this.nextClip,
    this.previousClip,
    this.monitorVolumeUp,
    this.monitorVolumeDown,
    this.masterVolumeUp,
    this.masterVolumeDown,
  });

  GlobalHotkeys copyWith({
    HotKey? playPause,
    bool clearPlayPause = false,
    HotKey? nextClip,
    bool clearNextClip = false,
    HotKey? previousClip,
    bool clearPreviousClip = false,
    HotKey? monitorVolumeUp,
    bool clearMonitorVolumeUp = false,
    HotKey? monitorVolumeDown,
    bool clearMonitorVolumeDown = false,
    HotKey? masterVolumeUp,
    bool clearMasterVolumeUp = false,
    HotKey? masterVolumeDown,
    bool clearMasterVolumeDown = false,
  }) {
    return GlobalHotkeys(
      playPause: clearPlayPause ? null : (playPause ?? this.playPause),
      nextClip: clearNextClip ? null : (nextClip ?? this.nextClip),
      previousClip: clearPreviousClip ? null : (previousClip ?? this.previousClip),
      monitorVolumeUp: clearMonitorVolumeUp ? null : (monitorVolumeUp ?? this.monitorVolumeUp),
      monitorVolumeDown: clearMonitorVolumeDown ? null : (monitorVolumeDown ?? this.monitorVolumeDown),
      masterVolumeUp: clearMasterVolumeUp ? null : (masterVolumeUp ?? this.masterVolumeUp),
      masterVolumeDown: clearMasterVolumeDown ? null : (masterVolumeDown ?? this.masterVolumeDown),
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'playPause': playPause?.toJson(),
      'nextClip': nextClip?.toJson(),
      'previousClip': previousClip?.toJson(),
      'monitorVolumeUp': monitorVolumeUp?.toJson(),
      'monitorVolumeDown': monitorVolumeDown?.toJson(),
      'masterVolumeUp': masterVolumeUp?.toJson(),
      'masterVolumeDown': masterVolumeDown?.toJson(),
    };
  }

  factory GlobalHotkeys.fromJson(Map<String, dynamic> json) {
    return GlobalHotkeys(
      playPause: json['playPause'] != null ? HotKey.fromJson(Map<String, dynamic>.from(json['playPause'])) : null,
      nextClip: json['nextClip'] != null ? HotKey.fromJson(Map<String, dynamic>.from(json['nextClip'])) : null,
      previousClip: json['previousClip'] != null ? HotKey.fromJson(Map<String, dynamic>.from(json['previousClip'])) : null,
      monitorVolumeUp: json['monitorVolumeUp'] != null ? HotKey.fromJson(Map<String, dynamic>.from(json['monitorVolumeUp'])) : null,
      monitorVolumeDown: json['monitorVolumeDown'] != null ? HotKey.fromJson(Map<String, dynamic>.from(json['monitorVolumeDown'])) : null,
      masterVolumeUp: json['masterVolumeUp'] != null ? HotKey.fromJson(Map<String, dynamic>.from(json['masterVolumeUp'])) : null,
      masterVolumeDown: json['masterVolumeDown'] != null ? HotKey.fromJson(Map<String, dynamic>.from(json['masterVolumeDown'])) : null,
    );
  }
}
