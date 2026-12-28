import { common } from '@kit.AbilityKit';
import baguabazi from 'libbaguabazi_ohos.so';

interface InitResp {
  ok: boolean;
  error?: string;
  appliedMigrations?: number;
  rules?: number;
  provinces?: number;
  cities?: number;
}

interface ApiResp {
  ok: boolean;
  error?: string;
}

interface City {
  name: string;
  longitude: number;
  latitude: number;
}

interface ProvincesResp {
  ok: boolean;
  error?: string;
  provinces: string[];
}

interface CitiesResp {
  ok: boolean;
  error?: string;
  cities: City[];
}

interface FindCityResp {
  ok: boolean;
  error?: string;
  city?: City;
}

interface ChartRecordItem {
  id: number;
  input_datetime: string;
  gender?: string;
  day_boundary: string;
  created_at: string;
}

interface RecordsResp {
  ok: boolean;
  error?: string;
  records: ChartRecordItem[];
}

interface JudgeResp {
  ok: boolean;
  error?: string;
  text: string;
  recordId?: number;
}

interface JudgeReq {
  datetime: string;
  gender: string;
  dayBoundary: string;
  midnightNextDayStem: boolean;
  longitude?: number;
  strengthMethod: string;
  mode: string;
  save: boolean;
}

const GENDER_OPTIONS: string[] = ['男', '女', '不排大运'];
const BOUNDARY_OPTIONS: string[] = ['子初换日(23:00)', '子正换日(00:00)'];
const STRENGTH_OPTIONS: string[] = ['简单粗评', '加权粗评'];
const MODE_OPTIONS: string[] = ['白话', '专业'];

const COLOR_PAPER = '#F2E8D2';
const COLOR_PAPER_LIGHT = '#FBF5E6';
const COLOR_CARD = '#E3D2B0';
const COLOR_INK = '#33261A';
const COLOR_INK_SOFT = '#7A6650';
const COLOR_LINE = '#C9B48F';
const COLOR_SEAL = '#9A2F24';
const COLOR_BROWN = '#7A5C3F';

@Entry
@Component
struct Index {
  @State dateText: string = '2000-01-01';
  @State timeText: string = '00:00';
  @State gender: string = '男';
  @State dayBoundary: string = '子初换日(23:00)';
  @State midnightNext: boolean = false;
  @State strengthLabel: string = '简单粗评';
  @State modeLabel: string = '白话';
  @State provinceList: string[] = [];
  @State cityList: City[] = [];
  @State provinceIndex: number = -1;
  @State cityIndex: number = -1;
  @State longitude: string = '';
  @State saveToHistory: boolean = false;
  @State resultText: string = '';
  @State errorText: string = '';
  @State statusText: string = '正在初始化数据库…';
  @State records: ChartRecordItem[] = [];
  @State showHistory: boolean = false;

  aboutToAppear(): void {
    this.initStore();
  }

  initStore(): void {
    const context = getContext(this) as common.UIAbilityContext;
    const dbPath = context.databaseDir + '/baguabazi.db';
    const resp: InitResp = JSON.parse(baguabazi.initStore(dbPath)) as InitResp;
    if (!resp.ok) {
      this.errorText = resp.error ?? '数据库初始化失败';
      this.statusText = '';
      return;
    }
    this.statusText = `批语 ${resp.rules ?? 0} 条 · 省市 ${resp.provinces ?? 0}/${resp.cities ?? 0}`;
    this.loadProvinces();
    this.loadRecords();
  }

  loadProvinces(): void {
    const resp: ProvincesResp = JSON.parse(baguabazi.provinces()) as ProvincesResp;
    if (resp.ok) {
      this.provinceList = resp.provinces;
    }
  }

  loadRecords(): void {
    const resp: RecordsResp = JSON.parse(baguabazi.listRecords('20')) as RecordsResp;
    if (resp.ok) {
      this.records = resp.records;
    } else if (resp.error !== undefined) {
      this.errorText = resp.error;
    }
  }

  selectProvince(index: number): void {
    this.provinceIndex = index;
    this.cityIndex = -1;
    this.longitude = '';
    this.cityList = [];
    const province = this.provinceList[index];
    if (province === undefined) {
      return;
    }
    const resp: CitiesResp = JSON.parse(baguabazi.cities(province)) as CitiesResp;
    if (resp.ok) {
      this.cityList = resp.cities;
    }
  }

  selectCity(index: number): void {
    this.cityIndex = index;
    const city = this.cityList[index];
    if (city !== undefined) {
      this.longitude = city.longitude.toFixed(2);
    }
  }

  pickDate(): void {
    DatePickerDialog.show({
      start: new Date('1900-01-01T00:00:00'),
      end: new Date('2100-12-31T00:00:00'),
      selected: new Date(this.dateText + 'T00:00:00'),
      onDateAccept: (value: Date) => {
        const month = (value.getMonth() + 1).toString().padStart(2, '0');
        const day = value.getDate().toString().padStart(2, '0');
        this.dateText = `${value.getFullYear()}-${month}-${day}`;
      }
    });
  }

  pickTime(): void {
    const parts = this.timeText.split(':');
    const selected = new Date(2000, 0, 1, Number(parts[0]), Number(parts[1]));
    TimePickerDialog.show({
      selected: selected,
      onAccept: (value: TimePickerResult) => {
        const hour = value.hour.toString().padStart(2, '0');
        const minute = value.minute.toString().padStart(2, '0');
        this.timeText = `${hour}:${minute}`;
      }
    });
  }

  parseLongitude(): number | undefined {
    const text = this.longitude.trim();
    if (text.length === 0) {
      return undefined;
    }
    const value = Number(text);
    if (Number.isNaN(value)) {
      return undefined;
    }
    return value;
  }

  doJudge(): void {
    this.errorText = '';
    const req: JudgeReq = {
      datetime: `${this.dateText} ${this.timeText}`,
      gender: this.gender,
      dayBoundary: this.dayBoundary === '子正换日(00:00)' ? 'midnight' : 'zichu',
      midnightNextDayStem: this.midnightNext,
      longitude: this.parseLongitude(),
      strengthMethod: this.strengthLabel === '加权粗评' ? 'weighted' : 'simple',
      mode: this.modeLabel === '专业' ? 'pro' : 'plain',
      save: this.saveToHistory
    };
    const resp: JudgeResp = JSON.parse(baguabazi.judge(JSON.stringify(req))) as JudgeResp;
    if (!resp.ok) {
      this.errorText = resp.error ?? '排盘失败';
      this.resultText = '';
      return;
    }
    this.resultText = resp.text;
    if (resp.recordId !== undefined) {
      this.statusText = `已保存排盘记录 #${resp.recordId}`;
      this.loadRecords();
    }
  }

  deleteRecord(id: number): void {
    const resp: ApiResp = JSON.parse(baguabazi.deleteRecord(id.toString())) as ApiResp;
    if (!resp.ok) {
      this.errorText = resp.error ?? '删除失败';
      return;
    }
    this.loadRecords();
  }

  loadRecord(record: ChartRecordItem): void {
    const parts = record.input_datetime.split(' ');
    if (parts.length >= 2) {
      this.dateText = parts[0];
      this.timeText = parts[1];
    }
    if (record.gender !== undefined) {
      this.gender = record.gender;
    }
    this.dayBoundary = record.day_boundary.indexOf('子正') >= 0 ? '子正换日(00:00)' : '子初换日(23:00)';
    this.showHistory = false;
    this.doJudge();
  }

  toSelectOptions(items: string[]): SelectOption[] {
    return items.map((item: string): SelectOption => {
      const option: SelectOption = { value: item };
      return option;
    });
  }

  build() {
    Scroll() {
      Column({ space: 10 }) {
        Row({ space: 8 }) {
          Text('八卦八字')
            .fontSize(26)
            .fontWeight(FontWeight.Bold)
            .fontColor(COLOR_INK)
            .letterSpacing(4)
          Text('卦')
            .fontSize(13)
            .fontColor(COLOR_SEAL)
            .padding({ left: 5, right: 5, top: 2, bottom: 2 })
            .border({ width: 1.5, color: COLOR_SEAL, radius: 4 })
        }.alignItems(VerticalAlign.Center)
        Text(this.statusText)
          .fontSize(12)
          .fontColor(COLOR_INK_SOFT)

        Row({ space: 6 }) {
          Text('出生时间').width(72).fontSize(14).fontColor(COLOR_INK)
          TextInput({ text: this.dateText })
            .layoutWeight(1)
            .fontSize(14)
            .fontColor(COLOR_INK)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .borderRadius(10)
            .border({ width: 1, color: COLOR_LINE })
            .onChange((value: string) => {
              this.dateText = value;
            })
          Button('选日期').fontSize(12).height(34).backgroundColor(COLOR_BROWN).fontColor(COLOR_PAPER_LIGHT).onClick(() => this.pickDate())
        }.width('100%')

        Row({ space: 6 }) {
          Text('时间').width(72).fontSize(14).fontColor(COLOR_INK)
          TextInput({ text: this.timeText })
            .layoutWeight(1)
            .fontSize(14)
            .fontColor(COLOR_INK)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .borderRadius(10)
            .border({ width: 1, color: COLOR_LINE })
            .onChange((value: string) => {
              this.timeText = value;
            })
          Button('选时间').fontSize(12).height(34).backgroundColor(COLOR_BROWN).fontColor(COLOR_PAPER_LIGHT).onClick(() => this.pickTime())
        }.width('100%')

        Row({ space: 6 }) {
          Text('性别').width(72).fontSize(14).fontColor(COLOR_INK)
          Select(this.toSelectOptions(GENDER_OPTIONS))
            .selected(GENDER_OPTIONS.indexOf(this.gender))
            .value(this.gender)
            .layoutWeight(1)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .fontColor(COLOR_INK)
            .selectedOptionBgColor(COLOR_CARD)
            .selectedOptionFontColor(COLOR_INK)
            .optionBgColor(COLOR_PAPER_LIGHT)
            .optionFontColor(COLOR_INK)
            .borderRadius(12)
            .onSelect((_index: number, value?: string) => {
              if (value !== undefined) {
                this.gender = value;
              }
            })
        }.width('100%')

        Row({ space: 6 }) {
          Text('换日').width(72).fontSize(14).fontColor(COLOR_INK)
          Select(this.toSelectOptions(BOUNDARY_OPTIONS))
            .selected(BOUNDARY_OPTIONS.indexOf(this.dayBoundary))
            .value(this.dayBoundary)
            .layoutWeight(1)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .fontColor(COLOR_INK)
            .selectedOptionBgColor(COLOR_CARD)
            .selectedOptionFontColor(COLOR_INK)
            .optionBgColor(COLOR_PAPER_LIGHT)
            .optionFontColor(COLOR_INK)
            .borderRadius(12)
            .onSelect((_index: number, value?: string) => {
              if (value !== undefined) {
                this.dayBoundary = value;
              }
            })
        }.width('100%')

        if (this.dayBoundary === '子正换日(00:00)') {
          Row({ space: 6 }) {
            Checkbox()
              .select(this.midnightNext)
              .selectedColor(COLOR_SEAL)
              .unselectedColor(COLOR_INK_SOFT)
              .onChange((checked: boolean) => {
                this.midnightNext = checked;
              })
            Text('晚子时时干按次日日干起').fontSize(13).fontColor(COLOR_INK)
          }.width('100%')
        }

        Row({ space: 6 }) {
          Text('省份').width(72).fontSize(14).fontColor(COLOR_INK)
          Select(this.toSelectOptions(this.provinceList))
            .selected(this.provinceIndex)
            .value(this.provinceIndex >= 0 ? this.provinceList[this.provinceIndex] : '请选择')
            .layoutWeight(1)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .fontColor(COLOR_INK)
            .selectedOptionBgColor(COLOR_CARD)
            .selectedOptionFontColor(COLOR_INK)
            .optionBgColor(COLOR_PAPER_LIGHT)
            .optionFontColor(COLOR_INK)
            .borderRadius(12)
            .onSelect((index: number) => {
              this.selectProvince(index);
            })
        }.width('100%')

        Row({ space: 6 }) {
          Text('城市').width(72).fontSize(14).fontColor(COLOR_INK)
          Select(this.toSelectOptions(this.cityList.map((city: City): string => city.name)))
            .selected(this.cityIndex)
            .value(this.cityIndex >= 0 ? this.cityList[this.cityIndex].name : '请选择')
            .layoutWeight(1)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .fontColor(COLOR_INK)
            .selectedOptionBgColor(COLOR_CARD)
            .selectedOptionFontColor(COLOR_INK)
            .optionBgColor(COLOR_PAPER_LIGHT)
            .optionFontColor(COLOR_INK)
            .borderRadius(12)
            .onSelect((index: number) => {
              this.selectCity(index);
            })
        }.width('100%')

        Row({ space: 6 }) {
          Text('经度').width(72).fontSize(14).fontColor(COLOR_INK)
          TextInput({ text: this.longitude, placeholder: '留空则不算真太阳时' })
            .layoutWeight(1)
            .fontSize(14)
            .fontColor(COLOR_INK)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .borderRadius(10)
            .border({ width: 1, color: COLOR_LINE })
            .onChange((value: string) => {
              this.longitude = value;
            })
        }.width('100%')

        Row({ space: 6 }) {
          Text('旺衰').width(72).fontSize(14).fontColor(COLOR_INK)
          Select(this.toSelectOptions(STRENGTH_OPTIONS))
            .selected(STRENGTH_OPTIONS.indexOf(this.strengthLabel))
            .value(this.strengthLabel)
            .layoutWeight(1)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .fontColor(COLOR_INK)
            .selectedOptionBgColor(COLOR_CARD)
            .selectedOptionFontColor(COLOR_INK)
            .optionBgColor(COLOR_PAPER_LIGHT)
            .optionFontColor(COLOR_INK)
            .borderRadius(12)
            .onSelect((_index: number, value?: string) => {
              if (value !== undefined) {
                this.strengthLabel = value;
              }
            })
        }.width('100%')

        Row({ space: 6 }) {
          Text('批语').width(72).fontSize(14).fontColor(COLOR_INK)
          Select(this.toSelectOptions(MODE_OPTIONS))
            .selected(MODE_OPTIONS.indexOf(this.modeLabel))
            .value(this.modeLabel)
            .layoutWeight(1)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .fontColor(COLOR_INK)
            .selectedOptionBgColor(COLOR_CARD)
            .selectedOptionFontColor(COLOR_INK)
            .optionBgColor(COLOR_PAPER_LIGHT)
            .optionFontColor(COLOR_INK)
            .borderRadius(12)
            .onSelect((_index: number, value?: string) => {
              if (value !== undefined) {
                this.modeLabel = value;
              }
            })
        }.width('100%')

        Row({ space: 6 }) {
          Checkbox()
            .select(this.saveToHistory)
            .selectedColor(COLOR_SEAL)
            .unselectedColor(COLOR_INK_SOFT)
            .onChange((checked: boolean) => {
              this.saveToHistory = checked;
            })
          Text('排盘后保存到历史记录').fontSize(13).fontColor(COLOR_INK)
        }.width('100%')

        Button('排盘并看批语')
          .width('100%')
          .height(44)
          .backgroundColor(COLOR_SEAL)
          .fontColor(COLOR_PAPER_LIGHT)
          .fontWeight(FontWeight.Bold)
          .onClick(() => this.doJudge())

        if (this.errorText !== '') {
          Text(this.errorText)
            .fontSize(13)
            .fontColor(COLOR_SEAL)
            .width('100%')
        }

        if (this.resultText !== '') {
          Text(this.resultText)
            .fontSize(12)
            .fontFamily('monospace')
            .fontColor(COLOR_INK)
            .width('100%')
            .padding(10)
            .backgroundColor(COLOR_PAPER_LIGHT)
            .borderRadius(10)
            .border({ width: 1, color: COLOR_LINE })
        }

        Button(this.showHistory ? '收起历史记录' : '历史记录')
          .width('100%')
          .backgroundColor(COLOR_BROWN)
          .fontColor(COLOR_PAPER_LIGHT)
          .onClick(() => {
            this.loadRecords();
            this.showHistory = !this.showHistory;
          })

        if (this.showHistory) {
          if (this.records.length === 0) {
            Text('暂无历史记录').fontSize(13).fontColor(COLOR_INK_SOFT)
          } else {
            ForEach(this.records, (record: ChartRecordItem) => {
              Row({ space: 6 }) {
                Column() {
                  Text(record.input_datetime).fontSize(14).fontColor(COLOR_INK)
                  Text(`#${record.id} ${record.gender ?? ''} ${record.day_boundary}`)
                    .fontSize(11)
                    .fontColor(COLOR_INK_SOFT)
                }.alignItems(HorizontalAlign.Start).layoutWeight(1)
                Button('载入').fontSize(12).height(30).backgroundColor(COLOR_BROWN)
                  .fontColor(COLOR_PAPER_LIGHT).onClick(() => this.loadRecord(record))
                Button('删除').fontSize(12).height(30).backgroundColor(COLOR_SEAL)
                  .fontColor(COLOR_PAPER_LIGHT).onClick(() => this.deleteRecord(record.id))
              }.width('100%').padding(8).backgroundColor(COLOR_PAPER_LIGHT).borderRadius(8)
                .border({ width: 1, color: COLOR_LINE })
            }, (record: ChartRecordItem): string => record.id.toString())
          }
        }
      }
      .width('100%')
      .padding(12)
      .alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .height('100%')
    .backgroundColor(COLOR_PAPER)
  }
}
